let sdk;
function loadSdk() {
  if (sdk) return sdk;
  sdk = new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = '/vendor/livekit-client-2.26.3.js';
    script.onload = () => window.LivekitClient ? resolve(window.LivekitClient) : reject();
    script.onerror = reject;
    document.head.append(script);
  }).catch(() => {
    sdk = undefined;
    throw new Error('بارگذاری صدا و تصویر ناموفق بود. دوباره تلاش کن.');
  });
  return sdk;
}

const controls = {
  microphone: ['روشن کردن میکروفون', 'خاموش کردن میکروفون'],
  camera: ['روشن کردن دوربین', 'خاموش کردن دوربین'],
  screen: ['اشتراک صفحه', 'توقف اشتراک صفحه'],
};

export class LessonMedia {
  constructor(request, report) {
    this.request = request;
    this.report = report;
    this.attempt = 0;
    this.tracks = new Map();
    this.audioOnly = false;
  }

  sync(view) {
    if (!view?.media_enabled || view.status !== 'live' || !view.generation) {
      this.reset();
      return;
    }
    const restart = this.view?.generation !== view.generation || this.view?.role !== view.role;
    if (restart) this.reset();
    this.view = view;
    if (restart) {
      this.panel = document.querySelector('#lesson-media');
      this.stage = this.panel.closest('.live-layout');
      this.panel.hidden = false;
      this.stage.querySelector('#media-retry').onclick = () => this.connect();
      this.stage.querySelector('#media-sound').onclick = () => {
        this.room?.startAudio().catch(() => this.report(new Error('پخش صدا فعال نشد.')));
      };
      this.stage.querySelector('#media-audio-only').onclick = () => {
        this.audioOnly = !this.audioOnly;
        this.updateSubscriptions();
        this.render();
      };
      for (const name of Object.keys(controls)) {
        this.stage.querySelector('#media-' + name).onclick = () => this.toggle(name);
      }
      this.connect();
    }
    if (!this.canUseMicrophone() && this.publication('microphone')?.track) {
      this.room.localParticipant.unpublishTrack(this.publication('microphone').track, true)
        .catch(() => {});
    }
    this.render();
  }

  reset() {
    if (!this.panel) return;
    this.attempt++;
    this.clearTracks();
    this.room?.disconnect(true).catch(() => {});
    this.room = undefined;
    this.panel.hidden = true;
    for (const button of this.stage.querySelectorAll('button[id^="media-"]')) button.hidden = true;
    this.stage.querySelector('#media-status').textContent = '';
    this.stage.querySelector('#media-screen-unavailable').hidden = true;
    delete this.stage.dataset.audioOnly;
    this.stage = undefined;
    this.panel = undefined;
    this.view = undefined;
    this.phase = 'idle';
    this.busy = undefined;
    this.audioOnly = false;
  }

  async connect() {
    if (!this.view || this.phase === 'connecting' || this.phase === 'connected') return;
    const attempt = ++this.attempt;
    this.phase = 'connecting';
    this.render();
    try {
      const client = await loadSdk();
      if (attempt !== this.attempt) return;
      const ticket = await this.request('/media', { generation: this.view.generation });
      if (attempt !== this.attempt) return;
      this.client = client;
      const room = new client.Room({
        adaptiveStream: true,
        dynacast: true,
        videoCaptureDefaults: { resolution: { width: 640, height: 360, frameRate: 20 } },
        publishDefaults: {
          videoEncoding: { maxBitrate: 350_000, maxFramerate: 20 },
          screenShareEncoding: { maxBitrate: 900_000, maxFramerate: 12 },
          audioPreset: { maxBitrate: 24_000 },
          dtx: true,
          stopMicTrackOnMute: true,
        },
      });
      this.room = room;
      this.bind(room, client.RoomEvent);
      await room.connect(ticket.url, ticket.token, { autoSubscribe: !this.audioOnly });
      if (attempt !== this.attempt) {
        await room.disconnect(true);
        return;
      }
      this.updateSubscriptions();
      this.phase = 'connected';
    } catch (error) {
      if (attempt !== this.attempt) return;
      const room = this.room;
      this.room = undefined;
      this.clearTracks();
      room?.disconnect(true).catch(() => {});
      this.phase = 'failed';
      this.report(error);
    }
    this.render();
  }

  bind(room, event) {
    const current = task => (...args) => {
      if (this.room === room) task(...args);
    };
    room.on(event.TrackSubscribed, current((track, publication) => this.attach(track, publication)));
    room.on(event.TrackUnsubscribed, current(track => this.detach(track)));
    room.on(event.LocalTrackPublished, current(publication => {
      if (publication.track?.kind === 'video') this.attach(publication.track, publication);
      this.render();
    }));
    room.on(event.LocalTrackUnpublished, current(publication => {
      if (publication.track) this.detach(publication.track);
      // Some SDK paths clear publication.track before dispatching this event.
      else if (publication.kind === 'video') this.detachSource(publication.source);
      this.render();
    }));
    room.on(event.TrackPublished, current(publication => this.subscribe(publication)));
    room.on(event.AudioPlaybackStatusChanged, current(() => this.render()));
    room.on(event.Reconnecting, current(() => {
      this.phase = 'connecting';
      this.render();
    }));
    room.on(event.Reconnected, current(() => {
      this.phase = 'connected';
      this.updateSubscriptions();
      this.render();
    }));
    room.on(event.Disconnected, current(() => {
      this.clearTracks();
      this.room = undefined;
      this.busy = undefined;
      this.phase = 'failed';
      this.render();
    }));
  }

  canUseMicrophone() {
    return this.view?.role === 'teacher' || this.view?.speaking === true;
  }

  publication(name) {
    if (!this.room) return undefined;
    const sources = this.client.Track.Source;
    const source = { microphone: sources.Microphone, camera: sources.Camera, screen: sources.ScreenShare }[name];
    return this.room.localParticipant.getTrackPublication(source);
  }

  async toggle(name) {
    const room = this.room;
    if (!room || this.phase !== 'connected' || this.busy) return;
    this.busy = name;
    this.render();
    try {
      const published = this.publication(name)?.track;
      if (published) {
        await room.localParticipant.unpublishTrack(published, true);
      } else if (name === 'microphone' && this.canUseMicrophone()) {
        if (this.view.role !== 'teacher') {
          await this.request('/media/microphone', { generation: this.view.generation });
        }
        if (this.room === room) await room.localParticipant.setMicrophoneEnabled(true);
      } else if (name === 'camera' && this.view.role === 'teacher') {
        await room.localParticipant.setCameraEnabled(true);
      } else if (name === 'screen' && this.view.role === 'teacher') {
        await room.localParticipant.setScreenShareEnabled(true, {
          audio: false,
          resolution: { width: 1280, height: 720, frameRate: 12 },
        }, { simulcast: false });
      }
    } catch (error) {
      if (this.room === room) {
        const message = error.name === 'NotAllowedError'
          ? 'دسترسی به دستگاه یا صفحه داده نشد.'
          : error.code ? error.message : 'فعال‌کردن رسانه ممکن نشد. دستگاه و اتصال را بررسی کن.';
        this.report(new Error(message));
      }
    } finally {
      if (this.room === room) {
        this.busy = undefined;
        this.render();
      }
    }
  }

  subscribe(publication) {
    publication.setSubscribed(publication.kind === 'audio' || !this.audioOnly);
  }

  updateSubscriptions() {
    for (const participant of this.room?.remoteParticipants.values() || []) {
      for (const publication of participant.trackPublications.values()) this.subscribe(publication);
    }
  }

  attach(track, publication) {
    if (this.tracks.has(track)) return;
    if (track.kind === 'audio') {
      const element = track.attach();
      this.panel.querySelector('#media-audio').append(element);
      this.tracks.set(track, { element });
    } else {
      const id = publication.source === this.client.Track.Source.ScreenShare ? 'screen' : 'camera';
      const figure = this.stage.querySelector('#media-preview-' + id);
      this.detachSource(publication.source);
      const element = figure.querySelector('video');
      track.attach(element);
      figure.hidden = false;
      this.tracks.set(track, { element, figure, source: publication.source });
    }
    this.render();
  }

  detachSource(source) {
    for (const [track, binding] of this.tracks) {
      if (binding.source === source) this.detach(track);
    }
  }

  detach(track) {
    const binding = this.tracks.get(track);
    if (!binding) return;
    track.detach(binding.element);
    if (binding.figure) binding.figure.hidden = true;
    else binding.element.remove();
    this.tracks.delete(track);
  }

  clearTracks() {
    for (const track of this.tracks.keys()) this.detach(track);
  }

  render() {
    if (!this.panel) return;
    const connected = this.phase === 'connected';
    const teacher = this.view.role === 'teacher';
    const status = this.stage.querySelector('#media-status');
    const statusText = {
      connecting: 'در حال اتصال به صدا و تصویر…',
      connected: 'صدا و تصویر متصل است.',
      failed: 'ارتباط صدا و تصویر قطع است.',
    }[this.phase] || '';
    if (status.textContent !== statusText) status.textContent = statusText;
    this.stage.querySelector('#media-retry').hidden = this.phase !== 'failed';
    this.stage.querySelector('#media-sound').hidden = !connected || this.room?.canPlaybackAudio !== false;
    const audioOnly = this.stage.querySelector('#media-audio-only');
    audioOnly.hidden = !connected || teacher;
    audioOnly.setAttribute('aria-pressed', String(this.audioOnly));
    this.stage.dataset.audioOnly = String(this.audioOnly);
    const canShare = Boolean(navigator.mediaDevices?.getDisplayMedia);
    this.stage.querySelector('#media-screen-unavailable').hidden = !connected || !teacher || canShare;
    for (const [name, labels] of Object.entries(controls)) {
      const button = this.stage.querySelector('#media-' + name);
      const active = Boolean(this.publication(name)?.track);
      button.hidden = name === 'microphone' ? !this.canUseMicrophone()
        : !teacher || (name === 'screen' && !canShare);
      button.disabled = !connected || Boolean(this.busy);
      const label = labels[Number(active)];
      if (button.getAttribute('aria-label') !== label) {
        button.setAttribute('aria-label', label);
        button.title = label;
        button.dataset.active = String(active);
      }
    }
  }
}
