import { LessonMedia } from './media.js';

const main = document.querySelector('#main');
const feedback = document.querySelector('#feedback');
const errors = {
  login_required: 'نام کاربری یا رمز رو بررسی کن.',
  invalid_input: 'اطلاعات واردشده معتبر نیست.',
  forbidden: 'به این کار دسترسی نداری.',
  room_full: 'ظرفیت کلاس پر شده.',
  room_changed: 'وضعیت کلاس تغییر کرده. دوباره تلاش کن.',
  not_found: 'این کلاس پیدا نشد.',
  try_later: 'چند لحظه صبر کن و دوباره تلاش کن.',
  media_unavailable: 'سرور صدا و تصویر در دسترس نیست. دوباره تلاش کن.',
  media_not_connected: 'اول به صدا و تصویر وصل شو، بعد میکروفون رو فعال کن.',
};
const parts = location.pathname.split('/');
const room = parts.length === 3 && parts[1] === 'class' && /^[a-f0-9]{32}$/.test(parts[2])
  ? '/api/classes/' + parts[2] : null;
const lessonMedia = new LessonMedia((path, data) => api(room + path, data), report);
let current, mode, signature, chatSignature, notified = false;
let refreshEpoch = 0;

async function api(url, data) {
  const response = await fetch(url, data === undefined ? {} : {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  });
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    const error = new Error(errors[body.error] || 'درخواست انجام نشد. اتصال رو بررسی کن.');
    error.code = response.status;
    throw error;
  }
  return response.status === 204 ? undefined : response.json();
}

function mount(name) {
  if (mode === name) return;
  mode = name;
  signature = undefined;
  chatSignature = undefined;
  main.replaceChildren(document.querySelector('#' + name).content.cloneNode(true));
}

function report(error) {
  feedback.textContent = error.message;
}

function bindForm(form, task) {
  form.onsubmit = async event => {
    event.preventDefault();
    const button = form.querySelector('button');
    if (button.disabled) return;
    button.disabled = true;
    feedback.textContent = '';
    try { await task(new FormData(form)); }
    catch (error) { report(error); }
    finally { button.disabled = false; }
  };
}

function makeButton(label, task, quiet = false) {
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = label;
  if (quiet) button.className = 'quiet';
  button.onclick = async () => {
    button.disabled = true;
    feedback.textContent = '';
    try { await task(); }
    catch (error) { report(error); }
    finally { button.disabled = false; }
  };
  return button;
}

async function dashboard() {
  let list;
  try { list = await api('/api/classes'); }
  catch (error) {
    if (error.code !== 401) throw error;
    mount('login');
    bindForm(document.querySelector('#login-form'), async data => {
      await api('/api/login', Object.fromEntries(data));
      await dashboard();
    });
    return;
  }
  mount('dashboard');
  document.querySelector('#logout').onclick = async () => {
    try { await api('/api/logout', {}); await dashboard(); }
    catch (error) { report(error); }
  };
  bindForm(document.querySelector('#create-form'), async data => {
    const created = await api('/api/classes', { name: data.get('name') });
    location.href = '/class/' + created.slug;
  });
  const target = document.querySelector('#classes');
  target.replaceChildren(...list.map(item => {
    const li = document.createElement('li');
    const a = document.createElement('a');
    a.href = '/class/' + item.slug;
    a.textContent = item.title;
    li.append(a);
    return li;
  }));
}

async function act(action, extra = {}) {
  await api(room + '/action', { action, generation: current.generation, ...extra });
  await refresh();
}

function updateRoom(view) {
  mount('room');
  document.querySelector('#room-title').textContent = view.title;
  const teacher = view.role === 'teacher';
  const live = view.status === 'live';
  const status = document.querySelector('#status');
  const statusText = live ? 'در حال برگزاری' : view.status === 'ended' ? 'جلسه پایان یافت' : 'در انتظار مدرس';
  if (status.textContent !== statusText) status.textContent = statusText;
  document.querySelector('#hint').textContent = live
    ? (view.speaking ? 'نوبت صحبت شماست.' : view.media_enabled ? '' : 'گفت‌وگو و نوبت صحبت فعال‌اند.')
    : (teacher ? 'هر وقت آماده‌ای، جلسه رو شروع کن.' : 'با شروع جلسه، همین صفحه به‌روزرسانی می‌شه.');
  lessonMedia.sync(view);
  const next = JSON.stringify([teacher, live, view.speaker, view.queue, view.people]);
  if (next !== signature) {
    signature = next;
    updateControls(view, teacher, live);
  }
  const nextChat = JSON.stringify(view.chat);
  if (live && nextChat !== chatSignature) {
    chatSignature = nextChat;
    updateChat(view.chat);
  }
}

function updateControls(view, teacher, live) {
  const controls = document.querySelector('#controls');
  const teacherTools = document.querySelector('#teacher-tools');
  const messages = document.querySelector('#messages');
  controls.replaceChildren();
  teacherTools.hidden = !teacher || !live;
  messages.hidden = !live;
  if (teacher) {
    controls.append(makeButton('کپی لینک دعوت', async () => {
      await navigator.clipboard.writeText(location.href);
      feedback.textContent = 'لینک کپی شد.';
    }, true));
    if (live) controls.append(makeButton('پایان برای همه', () => {
      if (confirm('این جلسه برای همه بسته می‌شه. پایان بدیم؟')) return act('end');
    }));
    else controls.append(makeButton('شروع جلسه', () => act('start')));
  } else {
    if (live) controls.append(makeButton('درخواست نوبت', () => act('raise')),
      makeButton('پس‌گرفتن درخواست', () => act('lower'), true));
    controls.append(makeButton('خروج', () => act('leave'), true));
  }
  if (!live) return;
  if (teacher) {
    const queue = document.querySelector('#queue');
    queue.replaceChildren(...(view.queue || []).map(person => {
      const li = document.createElement('li');
      li.className = 'person';
      const name = document.createElement('bdi');
      name.textContent = person.name;
      li.append(name);
      li.append(makeButton('دادن نوبت', () => act('grant', { id: person.id }), true));
      return li;
    }));
    if (view.speaker !== null) {
      const item = document.createElement('li');
      item.append(makeButton('پایان نوبت', () => act('revoke'), true));
      queue.append(item);
    }
    const people = document.querySelector('#people');
    people.replaceChildren(...(view.people || []).map(person => {
      const li = document.createElement('li');
      li.className = 'person';
      const name = document.createElement('bdi');
      name.textContent = person.name;
      li.append(name);
      li.append(makeButton('خارج کردن', () => act('remove', { id: person.id }), true));
      return li;
    }));
  }
  bindForm(document.querySelector('#chat-form'), async data => {
    await act('message', { text: data.get('text') });
    document.querySelector('#chat-form').reset();
  });
}

function updateChat(messages) {
  document.querySelector('#chat').replaceChildren(...messages.map(message => {
    const item = document.createElement('li');
    const label = document.createElement('strong');
    const name = document.createElement('bdi');
    name.textContent = message.name;
    label.append(name);
    item.append(label, document.createTextNode(' ' + message.text));
    return item;
  }));
}

async function refresh() {
  const epoch = ++refreshEpoch;
  const view = await api(room);
  if (epoch !== refreshEpoch) return;
  if (view.role === 'visitor') {
    lessonMedia.reset();
    const ended = current?.role === 'student' && view.status === 'ended';
    mount('join');
    document.querySelector('#class-title').textContent = view.title;
    if (ended) feedback.textContent = 'جلسه پایان یافت.';
    bindForm(document.querySelector('#join-form'), async data => {
      await api(room + '/join', { name: data.get('name') });
      await refresh();
    });
  } else {
    updateRoom(view);
  }
  current = view;
}

async function poll() {
  let interval = 2500;
  try {
    await refresh();
    if (notified) feedback.textContent = '';
    notified = false;
  } catch (error) {
    report(error);
    notified = true;
    interval = 7000;
  }
  setTimeout(poll, interval);
}

if (room) poll();
else dashboard().catch(report);
