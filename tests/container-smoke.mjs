import assert from 'node:assert/strict';

const origin = process.env.CLASSROOM_TEST_URL || 'http://127.0.0.1:3100';
const password = process.env.CLASSROOM_TEST_PASSWORD;
assert.ok(password, 'Set CLASSROOM_TEST_PASSWORD for the disposable test account');

async function call(path, { status = 200, cookie, body } = {}) {
  const headers = new Headers();
  if (cookie) headers.set('Cookie', cookie);
  if (body !== undefined) {
    headers.set('Content-Type', 'application/json');
    headers.set('Origin', origin);
  }
  const response = await fetch(origin + path, {
    method: body === undefined ? 'GET' : 'POST',
    body: body === undefined ? undefined : JSON.stringify(body),
    headers,
    signal: AbortSignal.timeout(5000),
  });
  assert.equal(response.status, status, path);
  return response;
}

function cookie(response) {
  const value = response.headers.get('set-cookie');
  assert.match(value, /HttpOnly/);
  assert.match(value, /SameSite=Strict/);
  return value.split(';')[0];
}

await call('/healthz', { status: 204 });
const page = await (await call('/')).text();
assert.match(page, /lang="fa" dir="rtl"/);
assert.match(page, /<link rel="icon" href="\/favicon\.ico"/);
const icon = await call('/favicon.ico');
assert.equal(icon.headers.get('content-type'), 'image/x-icon');
assert.deepEqual(new Uint8Array(await icon.arrayBuffer()).slice(0, 4), Uint8Array.of(0, 0, 1, 0));
const teacher = cookie(await call('/api/login', {
  status: 204, body: { username: 'teacher-ci', password },
}));
const existing = await (await call('/api/classes', { cookie: teacher })).json();
if (process.argv.includes('--check-volume')) {
  assert.ok(existing.some(item => item.title === 'کلاس آزمایشی کانتینر'));
  console.log('Verified persisted teacher and class after container restart.');
  process.exit(0);
}
const classroom = await (await call('/api/classes', {
  cookie: teacher, status: 201, body: { name: 'کلاس آزمایشی کانتینر' },
})).json();
const room = '/api/classes/' + classroom.slug;
const guest = cookie(await call(room + '/join', {
  status: 204, body: { name: 'دانشجو' },
}));
const state = async identity => (await call(room, { cookie: identity })).json();
const act = (identity, body, status = 204) => call(room + '/action', {
  cookie: identity, status, body,
});
assert.equal((await state(guest)).status, 'waiting');
await act(guest, { action: 'start' }, 403);
await act(teacher, { action: 'start' });
const live = await state(guest);
assert.equal(live.role, 'student');
assert.equal(live.status, 'live');
await act(guest, { action: 'raise', generation: live.generation });
const [{ id }] = (await state(teacher)).queue;
await act(teacher, { action: 'grant', id, generation: live.generation });
assert.equal((await state(guest)).speaking, true);
await act(teacher, { action: 'end', generation: live.generation });
assert.equal((await state(guest)).role, 'visitor');
console.log('Verified health, teacher login, guest wait/join, role boundaries, and session end.');
