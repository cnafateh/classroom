export async function initAdmin({ api, bindAction, bindForm }) {
  const roomsPanel = document.querySelector('#admin-rooms');
  const teachersPanel = document.querySelector('#admin-teachers');
  const roomDialog = document.querySelector('#room-settings');
  const teacherDialog = document.querySelector('#teacher-settings');
  const roomForm = roomDialog.querySelector('form');
  const teacherForm = teacherDialog.querySelector('form');
  const access = roomForm.elements.access;
  const password = roomForm.elements.password;
  const assignment = roomForm.elements.teacher_id;
  const tabs = document.querySelectorAll('[data-admin-pane]');
  let teachers, rooms, selectedRoom;

  for (const tab of tabs) tab.onclick = () => choose(tab.dataset.adminPane);
  function choose(pane) {
    for (const tab of tabs) tab.setAttribute('aria-pressed', String(tab.dataset.adminPane === pane));
    roomsPanel.hidden = pane !== 'rooms';
    teachersPanel.hidden = pane !== 'teachers';
  }

  function show(dialog, trigger) {
    dialog.querySelector('[role="alert"]').textContent = '';
    dialog.onclose = () => {
      dialog.querySelector('form').reset();
      if (trigger.isConnected) trigger.focus();
    };
    dialog.showModal();
  }

  for (const dialog of [roomDialog, teacherDialog]) {
    dialog.querySelector('.close-admin-dialog').onclick = () => dialog.close();
  }

  function setAccessFields() {
    const required = access.value === 'protected';
    password.closest('label').hidden = !required;
    password.disabled = !required;
    password.required = required && !selectedRoom?.password_required;
    document.querySelector('#settings-password-hint').hidden = !required;
    document.querySelector('#settings-password-hint').textContent = password.required
      ? 'رمز مشترک باید دست‌کم ۱۲ نویسه داشته باشد.'
      : 'برای حفظ رمز فعلی، این کادر را خالی بگذارید.';
  }

  function editRoom(room, trigger) {
    selectedRoom = room;
    document.querySelector('#room-settings-title').textContent = room ? 'تنظیمات اتاق' : 'ساخت اتاق';
    assignment.replaceChildren(...teachers.map(teacher => new Option(teacher.username, teacher.id)));
    roomForm.elements.name.value = room?.title || '';
    if (room) assignment.value = room.teacher_id;
    access.value = room?.password_required ? 'protected' : 'open';
    setAccessFields();
    show(roomDialog, trigger);
  }

  access.onchange = setAccessFields;
  bindAction(document.querySelector('#add-room'), button => {
    if (teachers.length) editRoom(null, button);
    else {
      choose('teachers');
      const addTeacher = document.querySelector('#add-teacher');
      show(teacherDialog, addTeacher);
    }
  });
  bindAction(document.querySelector('#add-teacher'), button => show(teacherDialog, button));
  bindForm(teacherForm, async form => {
    await api('/api/admin/teachers', Object.fromEntries(form));
    teacherDialog.close();
    await refresh();
  });
  bindForm(roomForm, async form => {
    const url = '/api/admin/classes' + (selectedRoom ? '/' + selectedRoom.slug : '');
    const body = {
      name: form.get('name'),
      teacher_id: Number(form.get('teacher_id')),
      password_required: access.value === 'protected',
    };
    if (body.password_required && form.get('password')) body.password = form.get('password');
    await api(url, body);
    roomDialog.close();
    await refresh();
  });

  async function refresh() {
    [teachers, rooms] = await Promise.all([api('/api/admin/teachers'), api('/api/admin/classes')]);
    const teachersById = new Map(teachers.map(item => [item.id, item.username]));
    document.querySelector('#admin-teachers-empty').hidden = teachers.length > 0;
    document.querySelector('#managed-teachers').replaceChildren(...teachers.map(teacher => {
      const row = document.createElement('li');
      const name = document.createElement('bdi');
      name.textContent = teacher.username;
      row.append(name);
      return row;
    }));
    document.querySelector('#admin-rooms-empty').hidden = rooms.length > 0;
    document.querySelector('#managed-rooms').replaceChildren(...rooms.map(room => {
      const row = document.createElement('li');
      const label = document.createElement('div');
      const title = document.createElement('strong');
      title.textContent = room.title;
      const detail = document.createElement('p');
      detail.className = 'small muted';
      const instructor = document.createElement('bdi');
      instructor.textContent = teachersById.get(room.teacher_id) || '';
      detail.append('مدرس ', instructor, room.password_required ? ' · ورود با رمز' : ' · ورود آزاد');
      if (room.live) detail.append(' · جلسه در حال برگزاری');
      label.append(title, detail);
      const actions = document.createElement('div');
      actions.className = 'row-actions';
      const link = document.createElement('a');
      link.href = '/class/' + room.slug;
      link.textContent = 'لینک ورود';
      link.setAttribute('aria-label', 'لینک ورود به ' + room.title);
      const edit = document.createElement('button');
      edit.type = 'button';
      edit.className = 'quiet';
      edit.textContent = 'تنظیمات';
      edit.setAttribute('aria-label', 'تنظیمات اتاق ' + room.title);
      edit.disabled = room.live;
      bindAction(edit, button => editRoom(room, button));
      actions.append(link, edit);
      row.append(label, actions);
      return row;
    }));
  }

  await refresh();
}
