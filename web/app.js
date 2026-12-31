import { LessonMedia } from './media.js';

const main = document.querySelector('#main');
const feedback = document.querySelector('#feedback');
const logout = document.querySelector('#logout');
const deviceDialog = document.querySelector('#devices');
const confirmation = document.querySelector('#confirmation');
const classPath = /^\/class\/[a-f0-9]{32}$/;
const room = classPath.test(location.pathname) ? '/api/classes/' + location.pathname.split('/')[2] : null;
const lessonMedia = new LessonMedia((path, data) => api(room + path, data), report);
const numbers = new Intl.NumberFormat('fa');
const errors = {
  login_required: 'نام کاربری یا رمز عبور را بررسی کنید.',
  invalid_input: 'اطلاعات واردشده معتبر نیست.',
  invalid_teacher: 'یک حساب مدرس برای اتاق انتخاب کنید.',
  username_taken: 'این نام کاربری قبلاً ثبت شده است.',
  password_length: 'رمز باید ۱۲ تا ۱۲۸ نویسه داشته باشد.',
  class_password_required: 'رمز اتاق را وارد کنید یا رمز را بررسی کنید.',
  class_is_live: 'تنظیمات اتاق بعد از پایان جلسه قابل ویرایش است.',
  forbidden: 'به این کار دسترسی ندارید.',
  room_full: 'ظرفیت کلاس تکمیل شده است.',
  room_changed: 'وضعیت جلسه تغییر کرده است. دوباره تلاش کنید.',
  not_found: 'این کلاس پیدا نشد. لینک دعوت را بررسی کنید.',
  try_later: 'چند لحظه صبر کنید و دوباره تلاش کنید.',
  media_unavailable: 'سرور صدا و تصویر در دسترس نیست. دوباره تلاش کنید.',
  media_not_connected: 'پس از اتصال صدا و تصویر، میکروفون را روشن کنید.',
};
let current, mode, rosterSignature, chatSignature, notified = false;
let refreshEpoch = 0;

async function api(url, data) {
  const response = await fetch(url, data === undefined ? {} : {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  });
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    const error = new Error(errors[body.error] || 'درخواست انجام نشد. اتصال را بررسی کنید.');
    error.code = response.status;
    throw error;
  }
  return response.status === 204 ? undefined : response.json();
}

function mount(name) {
  if (mode === name) return false;
  mode = name;
  rosterSignature = undefined;
  chatSignature = undefined;
  main.removeAttribute('aria-busy');
  main.replaceChildren(document.querySelector('#' + name).content.cloneNode(true));
  logout.hidden = name !== 'dashboard' && name !== 'admin';
  return true;
}

function report(error) {
  const target = document.querySelector('dialog[open] [role="alert"]') || feedback;
  target.textContent = error instanceof TypeError
    ? 'ارتباط با سرور برقرار نشد. اتصال را بررسی کنید.'
    : error.message;
}

function bindForm(form, task) {
  form.onsubmit = async event => {
    event.preventDefault();
    const button = form.querySelector('button[type="submit"]');
    if (button.disabled) return;
    button.disabled = true;
    feedback.textContent = '';
    const alert = form.querySelector('[role="alert"]');
    if (alert) alert.textContent = '';
    try { await task(new FormData(form)); }
    catch (error) { report(error); }
    finally { button.disabled = false; }
  };
}

function bindAction(button, task) {
  button.onclick = async () => {
    if (button.getAttribute('aria-busy') === 'true') return;
    button.setAttribute('aria-busy', 'true');
    feedback.textContent = '';
    try { await task(button); }
    catch (error) { report(error); }
    finally { button.removeAttribute('aria-busy'); }
  };
}

function makeButton(label, task) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'quiet';
  button.textContent = label;
  bindAction(button, task);
  return button;
}

async function dashboard(profile) {
  try { profile ??= await api('/api/profile'); }
  catch (error) {
    if (error.code !== 401) throw error;
    const signedOut = mode === 'dashboard' || mode === 'admin';
    if (!mount('login')) return;
    if (signedOut) main.querySelector('h1').focus();
    const password = document.querySelector('#password');
    const toggle = document.querySelector('#show-password');
    toggle.onclick = () => {
      const shown = password.type === 'password';
      password.type = shown ? 'text' : 'password';
      toggle.textContent = shown ? 'پنهان‌کردن' : 'نمایش';
      toggle.setAttribute('aria-pressed', String(shown));
    };
    bindForm(document.querySelector('#login-form'), async data => {
      await api('/api/login', Object.fromEntries(data));
      const identity = await api('/api/profile');
      const target = new URLSearchParams(location.search).get('next');
      if (identity.role === 'teacher' && classPath.test(target || '')) location.assign(target);
      else await dashboard(identity);
    });
    return;
  }
  const signedIn = mode === 'login';
  const admin = profile.role === 'admin';
  mount(admin ? 'admin' : 'dashboard');
  if (signedIn) main.querySelector('h1').focus();
  bindAction(logout, async () => {
    await api('/api/logout', {});
    await dashboard();
  });
  if (admin) {
    const { initAdmin } = await import('./admin.js');
    await initAdmin({ api, bindAction, bindForm });
    return;
  }
  const list = await api('/api/classes');
  bindForm(document.querySelector('#create-form'), async data => {
    const created = await api('/api/classes', { name: data.get('name') });
    location.href = '/class/' + created.slug;
  });
  document.querySelector('#classes-empty').hidden = list.length > 0;
  document.querySelector('#classes').replaceChildren(...list.map(item => {
    const li = document.createElement('li');
    const link = document.createElement('a');
    link.href = '/class/' + item.slug;
    const icon = document.createElement('span');
    icon.className = 'icon icon-room';
    icon.setAttribute('aria-hidden', 'true');
    const label = document.createElement('bdi');
    label.textContent = item.title;
    link.append(icon, label);
    li.append(link);
    return li;
  }));
}

async function act(action, extra = {}, generation = current.generation) {
  await api(room + '/action', { action, generation, ...extra });
  await refresh();
}

async function copyInvite() {
  const link = location.origin + location.pathname;
  try {
    await navigator.clipboard.writeText(link);
    feedback.textContent = 'لینک دعوت کپی شد.';
  } catch {
    const field = document.querySelector('#invite-link');
    if (!field.closest('[hidden]')) {
      field.focus();
      field.select();
      feedback.textContent = 'لینک را از کادر دعوت کپی کنید.';
      return;
    }
    feedback.textContent = 'نشانی همین صفحه را از نوار آدرس کپی کنید.';
  }
}

function confirmAction(trigger, title, description, label) {
  confirmation.querySelector('#confirm-title').textContent = title;
  confirmation.querySelector('#confirm-description').textContent = description;
  confirmation.querySelector('#confirm-action').textContent = label;
  confirmation.returnValue = '';
  confirmation.showModal();
  return new Promise(resolve => confirmation.addEventListener('close', () => {
    if (trigger.isConnected) trigger.focus({ preventScroll: true });
    resolve(confirmation.returnValue === 'approve');
  }, { once: true }));
}

function initRoom() {
  const root = document.querySelector('.lesson');
  const layout = root.querySelector('.live-layout');
  const panes = root.querySelectorAll('[data-room-pane]');
  for (const button of panes) button.onclick = () => {
    layout.dataset.pane = button.dataset.roomPane;
    for (const item of panes) item.setAttribute('aria-pressed', String(item === button));
  };
  const focus = root.querySelector('#focus-stage');
  focus.onclick = () => {
    const active = layout.toggleAttribute('data-focus');
    focus.setAttribute('aria-pressed', String(active));
    focus.textContent = active ? 'نمای کامل کلاس' : 'تمرکز روی ارائه';
  };
  const stage = root.querySelector('#presentation-stage');
  const fullscreen = root.querySelector('#fullscreen-stage');
  fullscreen.hidden = !document.fullscreenEnabled || !stage.requestFullscreen;
  bindAction(fullscreen, () => stage.requestFullscreen());
  root.querySelector('#invite-link').value = location.origin + location.pathname;
  bindAction(root.querySelector('#copy-invite'), copyInvite);
  bindAction(root.querySelector('#invite-live'), copyInvite);
  bindAction(root.querySelector('#start-lesson'), () => act('start'));
  bindAction(root.querySelector('#end-lesson'), async button => {
    const generation = current.generation;
    if (await confirmAction(button, 'پایان جلسه', 'با پایان جلسه، ارتباط همهٔ مهمان‌ها قطع می‌شود.', 'پایان جلسه برای همه')) {
      await act('end', {}, generation);
    }
  });
  bindAction(root.querySelector('#raise-hand'), () => act(current.hand_raised ? 'lower' : 'raise'));
  for (const button of root.querySelectorAll('.leave-lesson')) bindAction(button, () => act('leave'));
  bindForm(root.querySelector('#chat-form'), async data => {
    await act('message', { text: data.get('text') });
    root.querySelector('#chat-form').reset();
    root.querySelector('#message').focus();
  });
}

function updateRoom(view) {
  const joined = mode === 'join';
  if (mount('room')) initRoom();
  const teacher = view.role === 'teacher';
  const live = view.status === 'live';
  if (view.generation !== current?.generation) {
    chatSignature = undefined;
    if (deviceDialog.open) deviceDialog.close();
  }
  const title = document.querySelector('#room-title');
  title.textContent = view.title;
  document.title = view.title + ' · کلاس آنلاین';
  document.querySelector('#return-to-classes').hidden = !teacher;
  document.querySelector('#role-label').textContent = teacher ? 'مدرس' : 'مهمان';
  document.querySelector('#room-attendance').textContent = numbers.format(view.attendee_count) + ' مهمان';
  document.querySelector('#my-display-name').textContent = teacher ? '' : 'شما · ' + view.name;
  const status = document.querySelector('#status');
  const statusText = { live: 'در حال برگزاری', ended: 'جلسه پایان یافت', waiting: 'در انتظار مدرس' }[view.status];
  if (status.textContent !== statusText) status.textContent = statusText;
  status.dataset.state = view.status;
  const lobby = document.querySelector('#lobby');
  const liveLayout = document.querySelector('#live-layout');
  const moveFocus = (live && lobby.contains(document.activeElement))
    || (!live && liveLayout.contains(document.activeElement));
  lobby.hidden = live;
  liveLayout.hidden = !live;
  document.querySelector('#lobby-title').textContent = teacher ? 'آماده‌سازی جلسه' : 'اتاق انتظار';
  document.querySelector('#lobby-hint').textContent = teacher
    ? 'لینک دعوت را برای مهمان‌ها بفرستید. هر زمان آماده بودید، جلسه را شروع کنید.'
    : 'با شروع جلسه توسط مدرس، همین صفحه به‌طور خودکار وارد کلاس می‌شود.';
  document.querySelector('#lobby-invite').hidden = !teacher;
  document.querySelector('#start-lesson').hidden = !teacher;
  lobby.querySelector('.leave-lesson').hidden = teacher;
  lobby.querySelector('.device-check').hidden = !view.media_enabled;
  document.querySelector('#teacher-tools').hidden = !teacher;
  document.querySelector('#camera-pod').hidden = !view.media_enabled;
  document.querySelector('#invite-live').hidden = !teacher;
  document.querySelector('#end-lesson').hidden = !teacher;
  document.querySelector('#leave-live').hidden = teacher;
  document.querySelector('#stage-description').textContent = view.media_enabled
    ? teacher ? 'برای نمایش تصویر، دوربین یا اشتراک صفحه را روشن کنید.' : 'تصویر مدرس یا ارائه، پس از شروع پخش اینجا نمایش داده می‌شود.'
    : 'در این جلسه گفت‌وگو و نوبت صحبت در دسترس است.';
  const hint = document.querySelector('#hint');
  const hintText = view.speaking ? 'نوبت صحبت شماست.' : '';
  if (hint.textContent !== hintText) hint.textContent = hintText;
  const hand = document.querySelector('#raise-hand');
  hand.hidden = teacher || view.speaking;
  hand.setAttribute('aria-pressed', String(view.hand_raised));
  hand.querySelector('.control-label').textContent = view.hand_raised ? 'پس‌گرفتن درخواست' : 'درخواست نوبت';

  lessonMedia.sync(view);
  if (moveFocus || joined) (live ? title : document.querySelector('#lobby-title')).focus();
  if (!live) return;

  const nextRoster = JSON.stringify([view.speaker, view.queue, view.people]);
  if (teacher && nextRoster !== rosterSignature) {
    rosterSignature = nextRoster;
    updateRoster(view);
  }
  const nextChat = JSON.stringify(view.chat);
  if (nextChat !== chatSignature) {
    chatSignature = nextChat;
    updateChat(view.chat);
  }
}

function updateList(list, entries, makeItem) {
  const rows = new Map(Array.from(list.children, row => [row.dataset.key, row]));
  for (const [index, entry] of entries.entries()) {
    const row = rows.get(entry.key) || makeItem(entry);
    row.dataset.key = entry.key;
    if (list.children[index] !== row) list.insertBefore(row, list.children[index] || null);
    rows.delete(entry.key);
  }
  for (const row of rows.values()) row.remove();
}

function updateRoster(view) {
  const queue = view.queue || [];
  const people = view.people || [];
  const waiting = queue.map(person => ({ key: String(person.id), name: person.name, id: person.id }));
  const active = people.find(person => person.id === view.speaker);
  if (active) waiting.unshift({ key: 'speaker-' + active.id, name: active.name });
  const count = document.querySelector('#queue-count');
  count.textContent = numbers.format(queue.length) + ' در صف';
  count.hidden = queue.length === 0;
  document.querySelector('#queue-empty').hidden = waiting.length > 0;
  document.querySelector('#people-summary').textContent = 'شرکت‌کنندگان (' + numbers.format(people.length) + ')';
  document.querySelector('#people-empty').hidden = people.length > 0;

  const focused = document.activeElement;
  const queueList = document.querySelector('#queue');
  const peopleList = document.querySelector('#people');
  const rosterFocused = queueList.contains(focused) || peopleList.contains(focused);
  updateList(queueList, waiting, entry => {
    const item = personRow(entry.name);
    item.append(entry.id === undefined
      ? makeButton('پایان نوبت', () => act('revoke'))
      : makeButton('دادن نوبت', () => act('grant', { id: entry.id })));
    return item;
  });
  updateList(peopleList, people.map(person => ({ ...person, key: String(person.id) })), person => {
    const item = personRow(person.name);
    item.append(makeButton('خارج کردن', async button => {
      const generation = current.generation;
      if (await confirmAction(button, 'خارج کردن مهمان', 'از جلسه خارج شود؟ ' + person.name, 'خارج کردن مهمان')) {
        await act('remove', { id: person.id }, generation);
      }
    }));
    return item;
  });
  if (rosterFocused && document.activeElement !== focused) {
    const fallback = queueList.querySelector('button') || document.querySelector('#people-summary');
    (focused.isConnected ? focused : fallback).focus();
  }
}

function personRow(name) {
  const row = document.createElement('li');
  const label = document.createElement('bdi');
  label.textContent = name;
  row.append(label);
  return row;
}

function updateChat(messages) {
  const chat = document.querySelector('#chat');
  const follow = chat.scrollHeight - chat.scrollTop - chat.clientHeight < 24;
  document.querySelector('#chat-empty').hidden = messages.length > 0;
  let index = 0;
  for (const row of Array.from(chat.children)) {
    if (row.dataset.message === JSON.stringify(messages[index])) index++;
    else row.remove();
  }
  for (const message of messages.slice(index)) {
    const item = document.createElement('li');
    item.dataset.message = JSON.stringify(message);
    const label = document.createElement('strong');
    const name = document.createElement('bdi');
    name.textContent = message.name;
    label.append(name);
    if (message.teacher) label.append(' · مدرس');
    const body = document.createElement('p');
    body.dir = 'auto';
    body.textContent = message.text;
    item.append(label, body);
    chat.append(item);
  }
  if (follow) chat.scrollTop = chat.scrollHeight;
}

const preview = deviceDialog.querySelector('video');
const deviceStatus = deviceDialog.querySelector('#device-status');
const meter = deviceDialog.querySelector('#mic-level');
const captures = new Map();
let audioContext, frame, deviceEpoch = 0;

function stopCapture(kind) {
  captures.get(kind)?.getTracks().forEach(track => track.stop());
  captures.delete(kind);
  deviceDialog.querySelector('[data-device="' + kind + '"]').setAttribute('aria-pressed', 'false');
  if (kind === 'video') {
    preview.srcObject = null;
    preview.hidden = true;
  } else {
    cancelAnimationFrame(frame);
    audioContext?.close().catch(() => {});
    audioContext = undefined;
    meter.value = 0;
    meter.parentElement.hidden = true;
  }
}

for (const button of deviceDialog.querySelectorAll('[data-device]')) {
  const kind = button.dataset.device;
  const device = kind === 'video' ? 'دوربین' : 'میکروفون';
  button.onclick = async () => {
    if (button.getAttribute('aria-busy') === 'true') return;
    if (captures.has(kind)) {
      stopCapture(kind);
      deviceStatus.textContent = 'آزمایش ' + device + ' متوقف شد.';
      return;
    }
    const epoch = deviceEpoch;
    button.setAttribute('aria-busy', 'true');
    deviceStatus.textContent = 'در انتظار دسترسی به ' + device + '…';
    try {
      if (!navigator.mediaDevices?.getUserMedia) {
        deviceStatus.textContent = 'بررسی تجهیزات به مرورگر سازگار و اتصال امن نیاز دارد.';
        return;
      }
      if (kind === 'audio') {
        audioContext = new AudioContext();
        audioContext.resume().catch(() => {});
      }
      const stream = await navigator.mediaDevices.getUserMedia({ [kind]: true });
      if (epoch !== deviceEpoch || !deviceDialog.open) {
        stream.getTracks().forEach(track => track.stop());
        return;
      }
      captures.set(kind, stream);
      stream.getTracks()[0].addEventListener('ended', () => {
        if (captures.get(kind) !== stream) return;
        stopCapture(kind);
        deviceStatus.textContent = 'دسترسی به ' + device + ' قطع شد.';
      }, { once: true });
      button.setAttribute('aria-pressed', 'true');
      if (kind === 'video') {
        preview.srcObject = stream;
        preview.hidden = false;
      } else {
        const analyser = audioContext.createAnalyser();
        audioContext.createMediaStreamSource(stream).connect(analyser);
        const samples = new Float32Array(analyser.fftSize);
        meter.parentElement.hidden = false;
        const measure = () => {
          analyser.getFloatTimeDomainData(samples);
          meter.value = Math.min(1, Math.sqrt(samples.reduce((sum, value) => sum + value ** 2, 0) / samples.length) * 4);
          frame = requestAnimationFrame(measure);
        };
        measure();
      }
      deviceStatus.textContent = kind === 'video' ? 'پیش‌نمایش دوربین فعال است.' : 'صحبت کنید تا سطح صدا را ببینید.';
    } catch (error) {
      if (epoch !== deviceEpoch) return;
      stopCapture(kind);
      deviceStatus.textContent = error.name === 'NotAllowedError'
        ? 'دسترسی به ' + device + ' داده نشد. مجوز مرورگر را بررسی کنید.'
        : 'بررسی ' + device + ' انجام نشد. اتصال دستگاه را بررسی کنید.';
    } finally {
      if (epoch === deviceEpoch) button.removeAttribute('aria-busy');
    }
  };
}

function resetDevices() {
  deviceEpoch++;
  stopCapture('video');
  stopCapture('audio');
  deviceStatus.textContent = '';
  for (const button of deviceDialog.querySelectorAll('[data-device]')) button.removeAttribute('aria-busy');
}
deviceDialog.addEventListener('close', resetDevices);
window.addEventListener('pagehide', () => {
  if (deviceDialog.open) deviceDialog.close();
  resetDevices();
});
main.addEventListener('click', event => {
  if (event.target.closest('.device-check')) deviceDialog.showModal();
});

async function refresh() {
  const epoch = ++refreshEpoch;
  const view = await api(room);
  if (epoch !== refreshEpoch) return;
  if (view.role === 'visitor') {
    lessonMedia.reset();
    const left = mode === 'room';
    if (mount('join')) {
      document.querySelector('#teacher-entry').href = '/?next=' + encodeURIComponent(location.pathname);
      bindForm(document.querySelector('#join-form'), async data => {
        await api(room + '/join', Object.fromEntries(data));
        if (deviceDialog.open) deviceDialog.close();
        await refresh();
      });
    }
    const password = document.querySelector('#join-password');
    const secret = password.querySelector('input');
    password.hidden = !view.password_required;
    secret.disabled = !view.password_required;
    secret.required = view.password_required;
    const title = document.querySelector('#class-title');
    title.textContent = view.title;
    if (left) title.focus();
    document.title = view.title + ' · کلاس آنلاین';
    document.querySelector('#join-ended').hidden = view.status !== 'ended';
    document.querySelector('.entry .device-check').hidden = !view.media_enabled;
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
    if (!mode) {
      main.removeAttribute('aria-busy');
      main.querySelector('.loading')?.remove();
    }
    report(error);
    if (error.code === 404) return;
    notified = true;
    interval = 7000;
  }
  setTimeout(poll, interval);
}

if (room) poll();
else dashboard().catch(error => {
  main.removeAttribute('aria-busy');
  main.querySelector('.loading')?.remove();
  report(error);
});
