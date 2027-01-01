addToLibrary({
  $SFNET: {
    kinds: {
      wsOpen: 1,
      wsMessage: 2,
      wsClose: 3,
      wsError: 4,
      pcDescription: 5,
      pcState: 6,
      pcError: 7,
      dcIncoming: 8,
      dcOpen: 9,
      dcMessage: 10,
      dcClose: 11,
      dcError: 12,
    },
    descriptionFlags: {
      offer: 1,
      answer: 2,
      gatheringTimedOut: 4,
    },
    connectionStates: ['new', 'connecting', 'connected', 'disconnected', 'failed', 'closed'],
    headerSize: 16,
    entries: new Map(),
    events: [],
    head: 0,
    nextHandle: 1,
    register(entry) {
      const handle = SFNET.nextHandle++;
      SFNET.entries.set(handle, entry);
      return handle;
    },
    push(kind, handle, value, payload) {
      SFNET.events.push({ kind, handle, value, payload });
    },
    shift() {
      const event = SFNET.events[SFNET.head++];
      if (SFNET.head >= 256 && SFNET.head * 2 >= SFNET.events.length) {
        SFNET.events = SFNET.events.slice(SFNET.head);
        SFNET.head = 0;
      }
      return event;
    },
    release(handle, kind, value, payload) {
      const entry = SFNET.entries.get(handle);
      if (!entry) {
        return;
      }
      SFNET.entries.delete(handle);
      const owner = entry.owner ? SFNET.entries.get(entry.owner) : null;
      if (owner) {
        owner.channels.delete(handle);
      }
      SFNET.push(kind, handle, value, payload);
    },
    describe(error) {
      return String((error && (error.message || error.name)) || error);
    },
    socket(handle) {
      const entry = SFNET.entries.get(handle);
      return entry ? entry.socket : null;
    },
    connection(handle) {
      const entry = SFNET.entries.get(handle);
      return entry ? entry.connection : null;
    },
    channel(handle) {
      const entry = SFNET.entries.get(handle);
      return entry ? entry.channel : null;
    },
    attachChannel(owner, channel) {
      channel.binaryType = 'arraybuffer';
      const entry = { channel, owner, opened: false };
      const handle = SFNET.register(entry);
      SFNET.entries.get(owner).channels.add(handle);
      channel.onopen = () => {
        if (!entry.opened) {
          entry.opened = true;
          SFNET.push(SFNET.kinds.dcOpen, handle, owner, null);
        }
      };
      channel.onmessage = (event) =>
        SFNET.push(SFNET.kinds.dcMessage, handle, typeof event.data === 'string' ? 0 : 1, event.data);
      channel.onerror = (event) =>
        SFNET.push(SFNET.kinds.dcError, handle, owner, SFNET.describe(event.error || event));
      channel.onclose = () => SFNET.release(handle, SFNET.kinds.dcClose, owner, null);
      return handle;
    },
    waitForGathering(connection, timeoutMs) {
      return new Promise((resolve) => {
        if (connection.iceGatheringState === 'complete') {
          resolve(false);
          return;
        }
        let timer = 0;
        const finish = (timedOut) => {
          clearTimeout(timer);
          connection.removeEventListener('icegatheringstatechange', onStateChange);
          connection.removeEventListener('icecandidate', onCandidate);
          resolve(timedOut);
        };
        const onStateChange = () => {
          if (connection.iceGatheringState === 'complete') {
            finish(false);
          }
        };
        const onCandidate = (event) => {
          if (!event.candidate) {
            finish(false);
          }
        };
        connection.addEventListener('icegatheringstatechange', onStateChange);
        connection.addEventListener('icecandidate', onCandidate);
        timer = setTimeout(() => finish(true), Math.max(0, timeoutMs));
      });
    },
    publishDescription(handle, connection, timedOut) {
      if (!SFNET.entries.has(handle)) {
        return;
      }
      const description = connection.localDescription;
      const typeFlag = description.type === 'offer' ? SFNET.descriptionFlags.offer : SFNET.descriptionFlags.answer;
      const timeoutFlag = timedOut ? SFNET.descriptionFlags.gatheringTimedOut : 0;
      const json = JSON.stringify({ type: description.type, sdp: description.sdp });
      SFNET.push(SFNET.kinds.pcDescription, handle, typeFlag | timeoutFlag, json);
    },
    fail(handle, error) {
      if (SFNET.entries.has(handle)) {
        SFNET.push(SFNET.kinds.pcError, handle, 0, SFNET.describe(error));
      }
    },
  },

  sf_ws_open__deps: ['$SFNET', '$UTF8ToString'],
  sf_ws_open__sig: 'ip',
  sf_ws_open: (url) => {
    let socket;
    try {
      socket = new WebSocket(UTF8ToString(url));
    } catch (error) {
      return -1;
    }
    socket.binaryType = 'arraybuffer';
    const handle = SFNET.register({ socket });
    socket.onopen = () => SFNET.push(SFNET.kinds.wsOpen, handle, 0, null);
    socket.onmessage = (event) =>
      SFNET.push(SFNET.kinds.wsMessage, handle, typeof event.data === 'string' ? 0 : 1, event.data);
    socket.onerror = () => SFNET.push(SFNET.kinds.wsError, handle, 0, null);
    socket.onclose = (event) => SFNET.release(handle, SFNET.kinds.wsClose, event.code, event.reason);
    return handle;
  },

  sf_ws_send_text__deps: ['$SFNET', '$UTF8ToString'],
  sf_ws_send_text__sig: 'iip',
  sf_ws_send_text: (handle, text) => {
    const socket = SFNET.socket(handle);
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      return -1;
    }
    try {
      socket.send(UTF8ToString(text));
      return 0;
    } catch (error) {
      return -2;
    }
  },

  sf_ws_close__deps: ['$SFNET'],
  sf_ws_close__sig: 'ii',
  sf_ws_close: (handle) => {
    const socket = SFNET.socket(handle);
    if (!socket) {
      return -1;
    }
    socket.close(1000);
    return 0;
  },

  sf_pc_create__deps: ['$SFNET', '$UTF8ToString'],
  sf_pc_create__sig: 'ip',
  sf_pc_create: (config) => {
    let connection;
    try {
      const parsed = JSON.parse(UTF8ToString(config));
      connection = new RTCPeerConnection(Array.isArray(parsed) ? { iceServers: parsed } : parsed);
    } catch (error) {
      return -1;
    }
    const handle = SFNET.register({ connection, channels: new Set() });
    connection.onconnectionstatechange = () => {
      const state = connection.connectionState;
      SFNET.push(SFNET.kinds.pcState, handle, SFNET.connectionStates.indexOf(state), state);
    };
    connection.ondatachannel = (event) => {
      const channelHandle = SFNET.attachChannel(handle, event.channel);
      SFNET.push(SFNET.kinds.dcIncoming, channelHandle, handle, event.channel.label);
    };
    return handle;
  },

  sf_pc_create_channel__deps: ['$SFNET', '$UTF8ToString'],
  sf_pc_create_channel__sig: 'iipiii',
  sf_pc_create_channel: (handle, label, ordered, maxRetransmits, negotiatedId) => {
    const connection = SFNET.connection(handle);
    if (!connection) {
      return -1;
    }
    const options = { ordered: ordered !== 0 };
    if (maxRetransmits >= 0) {
      options.maxRetransmits = maxRetransmits;
    }
    if (negotiatedId >= 0) {
      options.negotiated = true;
      options.id = negotiatedId;
    }
    try {
      return SFNET.attachChannel(handle, connection.createDataChannel(UTF8ToString(label), options));
    } catch (error) {
      return -2;
    }
  },

  sf_pc_create_offer__deps: ['$SFNET'],
  sf_pc_create_offer__sig: 'iii',
  sf_pc_create_offer: (handle, gatherTimeoutMs) => {
    const connection = SFNET.connection(handle);
    if (!connection) {
      return -1;
    }
    connection
      .createOffer()
      .then((offer) => connection.setLocalDescription(offer))
      .then(() => SFNET.waitForGathering(connection, gatherTimeoutMs))
      .then((timedOut) => SFNET.publishDescription(handle, connection, timedOut))
      .catch((error) => SFNET.fail(handle, error));
    return 0;
  },

  sf_pc_accept_offer__deps: ['$SFNET', '$UTF8ToString'],
  sf_pc_accept_offer__sig: 'iipi',
  sf_pc_accept_offer: (handle, description, gatherTimeoutMs) => {
    const connection = SFNET.connection(handle);
    if (!connection) {
      return -1;
    }
    let offer;
    try {
      offer = JSON.parse(UTF8ToString(description));
    } catch (error) {
      return -2;
    }
    connection
      .setRemoteDescription(offer)
      .then(() => connection.createAnswer())
      .then((answer) => connection.setLocalDescription(answer))
      .then(() => SFNET.waitForGathering(connection, gatherTimeoutMs))
      .then((timedOut) => SFNET.publishDescription(handle, connection, timedOut))
      .catch((error) => SFNET.fail(handle, error));
    return 0;
  },

  sf_pc_accept_answer__deps: ['$SFNET', '$UTF8ToString'],
  sf_pc_accept_answer__sig: 'iip',
  sf_pc_accept_answer: (handle, description) => {
    const connection = SFNET.connection(handle);
    if (!connection) {
      return -1;
    }
    let answer;
    try {
      answer = JSON.parse(UTF8ToString(description));
    } catch (error) {
      return -2;
    }
    connection.setRemoteDescription(answer).catch((error) => SFNET.fail(handle, error));
    return 0;
  },

  sf_dc_send__deps: ['$SFNET'],
  sf_dc_send__sig: 'iipi',
  sf_dc_send: (handle, data, length) => {
    const channel = SFNET.channel(handle);
    if (!channel || channel.readyState !== 'open') {
      return -1;
    }
    try {
      channel.send(HEAPU8.slice(data, data + length));
      return 0;
    } catch (error) {
      return -2;
    }
  },

  sf_dc_buffered_amount__deps: ['$SFNET'],
  sf_dc_buffered_amount__sig: 'ii',
  sf_dc_buffered_amount: (handle) => {
    const channel = SFNET.channel(handle);
    return channel ? channel.bufferedAmount : -1;
  },

  sf_dc_close__deps: ['$SFNET'],
  sf_dc_close__sig: 'ii',
  sf_dc_close: (handle) => {
    const channel = SFNET.channel(handle);
    if (!channel) {
      return -1;
    }
    channel.close();
    return 0;
  },

  sf_pc_close__deps: ['$SFNET'],
  sf_pc_close__sig: 'ii',
  sf_pc_close: (handle) => {
    const entry = SFNET.entries.get(handle);
    if (!entry || !entry.connection) {
      return -1;
    }
    for (const channelHandle of entry.channels) {
      SFNET.entries.delete(channelHandle);
    }
    SFNET.entries.delete(handle);
    entry.connection.close();
    return 0;
  },

  sf_location_hash__deps: ['$lengthBytesUTF8', '$stringToUTF8'],
  sf_location_hash__sig: 'ipi',
  sf_location_hash: (buffer, capacity) => {
    const text = location.hash;
    const length = lengthBytesUTF8(text);
    if (length + 1 > capacity) {
      return length + 1;
    }
    stringToUTF8(text, buffer, length + 1);
    return length;
  },

  sf_pads_wanted__sig: 'i',
  sf_pads_wanted: () => (window.sandfightPads ? 1 : 0),

  sf_pads_publish__deps: ['$UTF8ToString'],
  sf_pads_publish__sig: 'vp',
  sf_pads_publish: (report) => {
    window.sandfightPads = UTF8ToString(report)
      .split(';')
      .filter(Boolean)
      .map((entry) => {
        const [name, x, y, width, height, idle] = entry.split(' ');
        return { name, x: +x, y: +y, width: +width, height: +height, idle: idle === '1' };
      });
  },

  sf_scene_publish__sig: 'viiiii',
  sf_scene_publish: (frame, x, y, start, done) => {
    window.sandfightScene = { frame, x, y, start: start < 0 ? null : start, done: done !== 0 };
  },

  sf_text_available__sig: 'i',
  sf_text_available: () => (window.sandfightText ? 1 : 0),

  sf_text_show__deps: ['$UTF8ToString'],
  sf_text_show__sig: 'vp',
  sf_text_show: (fields) => {
    if (window.sandfightText) {
      window.sandfightText.show(JSON.parse(UTF8ToString(fields)));
    }
  },

  sf_text_hide__sig: 'v',
  sf_text_hide: () => {
    if (window.sandfightText) {
      window.sandfightText.hide();
    }
  },

  sf_text_read__deps: ['$lengthBytesUTF8', '$stringToUTF8'],
  sf_text_read__sig: 'ipi',
  sf_text_read: (buffer, capacity) => {
    const reply = window.sandfightText && window.sandfightText.read();
    if (!reply) {
      return 0;
    }
    const text = JSON.stringify(reply);
    const length = lengthBytesUTF8(text);
    if (length + 1 > capacity) {
      return 0;
    }
    stringToUTF8(text, buffer, length + 1);
    return length;
  },

  sf_pointer_coarse__sig: 'i',
  sf_pointer_coarse: () => (window.matchMedia('(pointer: coarse)').matches ? 1 : 0),

  sf_vibration_available__sig: 'i',
  sf_vibration_available: () =>
    typeof navigator.vibrate === 'function' && window.matchMedia('(pointer: coarse)').matches ? 1 : 0,

  sf_vibrate__sig: 'vi',
  sf_vibrate: (millis) => {
    if (typeof navigator.vibrate !== 'function' || document.hidden) {
      return;
    }
    try {
      navigator.vibrate(millis);
    } catch {
      return;
    }
  },

  sf_online__sig: 'i',
  sf_online: () => (navigator.onLine ? 1 : 0),

  sf_user_gestured__sig: 'i',
  sf_user_gestured: () => (!navigator.userActivation || navigator.userActivation.hasBeenActive ? 1 : 0),

  $SFWHEEL: {
    pending: 0,
    canvas: null,
    pixelsPerNotch: 100,
    linesPerNotch: 3,
    notches(event) {
      const units = [SFWHEEL.pixelsPerNotch, SFWHEEL.linesPerNotch, 1][event.deltaMode] || 1;
      return Math.max(-1, Math.min(1, event.deltaY / units));
    },
    watch() {
      const canvas = Module['canvas'];
      if (!canvas || SFWHEEL.canvas === canvas) {
        return;
      }
      SFWHEEL.canvas = canvas;
      canvas.addEventListener('wheel', (event) => (SFWHEEL.pending -= SFWHEEL.notches(event)), { passive: true });
    },
  },

  sf_wheel_delta__deps: ['$SFWHEEL'],
  sf_wheel_delta__sig: 'f',
  sf_wheel_delta: () => {
    SFWHEEL.watch();
    const pending = SFWHEEL.pending;
    SFWHEEL.pending = 0;
    return pending;
  },

  $SFTAPS: {
    pending: [],
    canvas: null,
    limit: 8,
    remember(event) {
      const bounds = SFTAPS.canvas.getBoundingClientRect();
      if (!bounds.width || !bounds.height) {
        return;
      }
      for (const touch of event.changedTouches) {
        SFTAPS.pending.push({
          id: touch.identifier | 0,
          x: (touch.clientX - bounds.left) / bounds.width,
          y: (touch.clientY - bounds.top) / bounds.height,
        });
      }
      SFTAPS.pending.splice(0, SFTAPS.pending.length - SFTAPS.limit);
    },
    watch() {
      const canvas = Module['canvas'];
      if (!canvas || SFTAPS.canvas === canvas) {
        return;
      }
      SFTAPS.canvas = canvas;
      canvas.addEventListener('touchstart', (event) => SFTAPS.remember(event), { passive: true });
    },
  },

  sf_touch_downs__deps: ['$SFTAPS'],
  sf_touch_downs__sig: 'ippi',
  sf_touch_downs: (ids, positions, capacity) => {
    SFTAPS.watch();
    const taken = SFTAPS.pending.splice(0).slice(-capacity);
    taken.forEach((tap, index) => {
      HEAP32[(ids >> 2) + index] = tap.id;
      HEAPF32[(positions >> 2) + index * 2] = tap.x;
      HEAPF32[(positions >> 2) + index * 2 + 1] = tap.y;
    });
    return taken.length;
  },

  $SFGESTES: {
    pending: [],
    watched: false,
    limit: 8,
    remember(event) {
      SFGESTES.pending.push(event.timeStamp);
      SFGESTES.pending.splice(0, SFGESTES.pending.length - SFGESTES.limit);
    },
    watch() {
      if (SFGESTES.watched) {
        return;
      }
      SFGESTES.watched = true;
      for (const type of ['keydown', 'mousedown', 'touchstart']) {
        window.addEventListener(type, (event) => SFGESTES.remember(event), { capture: true, passive: true });
      }
    },
  },

  sf_input_ages__deps: ['$SFGESTES'],
  sf_input_ages__sig: 'ipi',
  sf_input_ages: (ages, capacity) => {
    SFGESTES.watch();
    const now = performance.now();
    const taken = SFGESTES.pending.splice(0).slice(-capacity);
    taken.forEach((stamp, index) => {
      HEAPF64[(ages >> 3) + index] = now - stamp;
    });
    return taken.length;
  },

  $SFCANVAS: {
    canvas: null,
    size: null,
    watch() {
      const canvas = Module['canvas'];
      if (!canvas || SFCANVAS.canvas === canvas) {
        return;
      }
      SFCANVAS.canvas = canvas;
      const bounds = canvas.getBoundingClientRect();
      SFCANVAS.size = [bounds.width, bounds.height];
      new ResizeObserver((entries) => {
        const box = entries[entries.length - 1].contentRect;
        SFCANVAS.size = [box.width, box.height];
      }).observe(canvas);
    },
  },

  sf_canvas_size__deps: ['$SFCANVAS'],
  sf_canvas_size__sig: 'ip',
  sf_canvas_size: (size) => {
    SFCANVAS.watch();
    if (!SFCANVAS.size) {
      return 0;
    }
    HEAPF64.set(SFCANVAS.size, size >> 3);
    return 1;
  },

  $SFPADS: {
    known: new Set(),
    watched: false,
    watch() {
      if (SFPADS.watched) {
        return;
      }
      SFPADS.watched = true;
      window.addEventListener('gamepadconnected', (event) => SFPADS.known.add(event.gamepad.index));
      window.addEventListener('gamepaddisconnected', (event) => SFPADS.known.delete(event.gamepad.index));
      try {
        for (const pad of navigator.getGamepads()) {
          if (pad) {
            SFPADS.known.add(pad.index);
          }
        }
      } catch (error) {
        return;
      }
    },
  },

  emscripten_sample_gamepad_data__deps: ['$SFPADS', '$JSEvents'],
  emscripten_sample_gamepad_data: () => {
    SFPADS.watch();
    try {
      if (navigator.getGamepads) {
        JSEvents.lastGamepadState = SFPADS.known.size ? navigator.getGamepads() : [];
        return JSEvents.lastGamepadState ? 0 : -1;
      }
    } catch (error) {
      navigator.getGamepads = null;
    }
    return -1;
  },

  sf_safe_insets__sig: 'vp',
  sf_safe_insets: (sides) => {
    const measured = window.sandfightSafeArea ? window.sandfightSafeArea() : [];
    for (let side = 0; side < 4; side += 1) {
      HEAPF32[(sides >> 2) + side] = measured[side] || 0;
    }
  },

  sf_keyboard_declared__sig: 'i',
  sf_keyboard_declared: () => (window.sandfightHardware && window.sandfightHardware.keyboard ? 1 : 0),

  sf_storage_get__deps: ['$lengthBytesUTF8', '$stringToUTF8'],
  sf_storage_get__sig: 'ipi',
  sf_storage_get: (buffer, capacity) => {
    let text = '';
    try {
      text = localStorage.getItem('sandfight.settings') || '';
    } catch (error) {
      text = '';
    }
    const length = lengthBytesUTF8(text);
    if (length + 1 > capacity) {
      return length + 1;
    }
    stringToUTF8(text, buffer, length + 1);
    return length;
  },

  sf_storage_set__deps: ['$UTF8ToString'],
  sf_storage_set__sig: 'vp',
  sf_storage_set: (text) => {
    try {
      localStorage.setItem('sandfight.settings', UTF8ToString(text));
    } catch (error) {
      return;
    }
  },

  sf_language_request__deps: ['$UTF8ToString'],
  sf_language_request__sig: 'vp',
  sf_language_request: (choice) => {
    if (window.sandfightLoadLanguage) {
      window.sandfightLoadLanguage(UTF8ToString(choice));
    }
  },

  sf_language_take__deps: ['$lengthBytesUTF8', '$stringToUTF8'],
  sf_language_take__sig: 'ipi',
  sf_language_take: (buffer, capacity) => {
    const arrived = window.sandfightLanguage;
    if (!arrived) {
      return 0;
    }
    const message = [arrived.code, arrived.system, arrived.text].join('\n');
    const length = lengthBytesUTF8(message);
    if (length + 1 > capacity) {
      return length + 1;
    }
    stringToUTF8(message, buffer, length + 1);
    window.sandfightLanguage = undefined;
    return length;
  },

  sf_resume_wanted__sig: 'i',
  sf_resume_wanted: () => (window.sandfightResume && window.sandfightResume.wanted() ? 1 : 0),

  sf_resume_keep__sig: 'ipi',
  sf_resume_keep: (pointer, length) => {
    if (!window.sandfightResume) {
      return 0;
    }
    const bytes = HEAPU8.subarray(pointer, pointer + length);
    const parts = [];
    for (let start = 0; start < bytes.length; start += 0x8000) {
      parts.push(String.fromCharCode.apply(null, bytes.subarray(start, start + 0x8000)));
    }
    try {
      sessionStorage.removeItem('sandfight.resume');
      sessionStorage.setItem('sandfight.resume', btoa(parts.join('')));
    } catch (error) {
      return 0;
    }
    if (window.sandfightResume.reload()) {
      return 1;
    }
    try {
      sessionStorage.removeItem('sandfight.resume');
    } catch (error) {
      return 0;
    }
    return 0;
  },

  sf_resume_take__sig: 'ipi',
  sf_resume_take: (buffer, capacity) => {
    let binary = '';
    try {
      const text = sessionStorage.getItem('sandfight.resume');
      if (!text) {
        return 0;
      }
      try {
        binary = atob(text);
      } catch (error) {
        sessionStorage.removeItem('sandfight.resume');
        return 0;
      }
      if (binary.length > capacity) {
        return binary.length;
      }
      sessionStorage.removeItem('sandfight.resume');
    } catch (error) {
      return 0;
    }
    for (let index = 0; index < binary.length; index += 1) {
      HEAPU8[buffer + index] = binary.charCodeAt(index);
    }
    return binary.length;
  },

  sf_profile_save__deps: ['$UTF8ToString'],
  sf_profile_save__sig: 'vpip',
  sf_profile_save: (pointer, length, name) => {
    const bytes = HEAPU8.slice(pointer, pointer + length);
    const url = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = UTF8ToString(name);
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 60000);
  },

  sf_location_search__deps: ['$lengthBytesUTF8', '$stringToUTF8'],
  sf_location_search__sig: 'ipi',
  sf_location_search: (buffer, capacity) => {
    const text = location.search;
    const length = lengthBytesUTF8(text);
    if (length + 1 > capacity) {
      return length + 1;
    }
    stringToUTF8(text, buffer, length + 1);
    return length;
  },

  $SFRADIO: {
    service: '5af1d000-7c2e-4b6a-9d3e-2f0c8a51b601',
    seat: '5af1d002-7c2e-4b6a-9d3e-2f0c8a51b601',
    up: '5af1d003-7c2e-4b6a-9d3e-2f0c8a51b601',
    down: [
      '5af1d010-7c2e-4b6a-9d3e-2f0c8a51b601',
      '5af1d011-7c2e-4b6a-9d3e-2f0c8a51b601',
      '5af1d012-7c2e-4b6a-9d3e-2f0c8a51b601',
    ],
    noSeat: 255,
    room: 512,
    connectPatienceMs: 12000,
    retryMs: 600,
    retries: 2,
    queueLimit: 64,
    flushPatienceMs: 500,
    lastWritesMs: 100,
    kinds: { opened: 2, frame: 3, full: 4, closed: 5 },
    commands: { connect: 4, send: 5, close: 6 },
    watched: false,
    available: -1,
    choice: 0,
    round: 0,
    device: null,
    current: null,
    ending: null,
    events: [],
    sleep: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
    watch: () => {
      if (SFRADIO.watched) {
        return;
      }
      SFRADIO.watched = true;
      const radio = navigator.bluetooth;
      if (!radio) {
        SFRADIO.available = 0;
        return;
      }
      const answer = (value) => (SFRADIO.available = value ? 1 : 0);
      try {
        radio.getAvailability().then(answer, () => answer(false));
        radio.addEventListener('availabilitychanged', (event) => answer(event.value));
      } catch (error) {
        answer(false);
      }
    },
    push: (kind, link, extra) => {
      const body = extra || [];
      const record = new Uint8Array(9 + body.length);
      const view = new DataView(record.buffer);
      view.setUint32(0, 5 + body.length, true);
      record[4] = kind;
      view.setUint32(5, link, true);
      record.set(body, 9);
      SFRADIO.events.push(record);
    },
    short: (value) => [value & 255, value >> 8],
    connect: (link) => {
      SFRADIO.leave();
      if (!SFRADIO.device) {
        SFRADIO.push(SFRADIO.kinds.closed, link);
        return;
      }
      const session = {
        link,
        device: SFRADIO.device,
        alive: true,
        ready: false,
        queue: [],
        pumping: null,
        up: null,
        down: null,
        timer: 0,
        lost: null,
        heard: null,
      };
      SFRADIO.current = session;
      (SFRADIO.ending || Promise.resolve()).then(() => SFRADIO.open(session));
    },
    open: (session) => {
      if (!session.alive) {
        return;
      }
      session.lost = () => SFRADIO.end(session, SFRADIO.kinds.closed);
      session.timer = setTimeout(session.lost, SFRADIO.connectPatienceMs);
      SFRADIO.join(session).catch(session.lost);
    },
    join: async (session) => {
      const alive = (value) => {
        if (!session.alive) {
          throw new Error('abandon');
        }
        return value;
      };
      const gatt = session.device.gatt;
      let server = null;
      for (let attempt = 0; !server; attempt += 1) {
        try {
          server = await gatt.connect();
        } catch (error) {
          if (attempt >= SFRADIO.retries) {
            throw error;
          }
          await SFRADIO.sleep(SFRADIO.retryMs);
        }
        alive();
      }
      session.device.addEventListener('gattserverdisconnected', session.lost);
      const service = alive(await server.getPrimaryService(SFRADIO.service));
      const place = alive(await service.getCharacteristic(SFRADIO.seat));
      const seat = alive(await place.readValue()).getUint8(0);
      if (seat === SFRADIO.noSeat) {
        SFRADIO.end(session, SFRADIO.kinds.full);
        return;
      }
      const up = alive(await service.getCharacteristic(SFRADIO.up));
      const down = alive(await service.getCharacteristic(SFRADIO.down[seat]));
      session.heard = () => {
        const value = down.value;
        if (!session.alive || !value) {
          return;
        }
        const frame = new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
        const body = new Uint8Array(2 + frame.length);
        body.set(SFRADIO.short(frame.length));
        body.set(frame, 2);
        SFRADIO.push(SFRADIO.kinds.frame, session.link, body);
      };
      session.down = down;
      down.addEventListener('characteristicvaluechanged', session.heard);
      alive(await down.startNotifications());
      clearTimeout(session.timer);
      session.up = up;
      session.ready = true;
      SFRADIO.push(SFRADIO.kinds.opened, session.link, SFRADIO.short(SFRADIO.room));
    },
    drop: (session) => {
      session.alive = false;
      session.queue.length = 0;
      clearTimeout(session.timer);
      session.device.removeEventListener('gattserverdisconnected', session.lost);
      if (session.down) {
        session.down.removeEventListener('characteristicvaluechanged', session.heard);
      }
      session.device.gatt.disconnect();
    },
    end: (session, kind) => {
      if (!session.alive || SFRADIO.current !== session) {
        return;
      }
      SFRADIO.current = null;
      SFRADIO.drop(session);
      SFRADIO.push(kind, session.link);
    },
    leave: () => {
      const session = SFRADIO.current;
      if (!session) {
        return;
      }
      SFRADIO.current = null;
      session.alive = false;
      clearTimeout(session.timer);
      if (!session.ready) {
        SFRADIO.drop(session);
        return;
      }
      const flushed = Promise.race([session.pumping, SFRADIO.sleep(SFRADIO.flushPatienceMs)]);
      SFRADIO.ending = flushed.then(() => SFRADIO.sleep(SFRADIO.lastWritesMs)).then(() => SFRADIO.drop(session));
    },
    send: (link, frame) => {
      const session = SFRADIO.current;
      if (!session || session.link !== link || !session.ready || session.queue.length >= SFRADIO.queueLimit) {
        return;
      }
      session.queue.push(frame);
      if (!session.pumping) {
        session.pumping = SFRADIO.pump(session);
      }
    },
    pump: async (session) => {
      await null;
      while (session.queue.length) {
        try {
          await session.up.writeValueWithoutResponse(session.queue.shift());
        } catch (error) {
          continue;
        }
      }
      session.pumping = null;
    },
    execute: (bytes) => {
      const view = new DataView(bytes.buffer);
      let start = 0;
      while (start + 4 <= bytes.length) {
        const body = start + 4;
        const kind = bytes[body];
        const link = body + 5 <= bytes.length ? view.getUint32(body + 1, true) : 0;
        if (kind === SFRADIO.commands.connect) {
          SFRADIO.connect(link);
        } else if (kind === SFRADIO.commands.send) {
          SFRADIO.send(link, bytes.slice(body + 7, body + 7 + view.getUint16(body + 5, true)));
        } else if (kind === SFRADIO.commands.close && SFRADIO.current && SFRADIO.current.link === link) {
          SFRADIO.leave();
        }
        start = body + view.getUint32(start, true);
      }
    },
  },

  sf_radio_available__deps: ['$SFRADIO'],
  sf_radio_available__sig: 'i',
  sf_radio_available: () => {
    SFRADIO.watch();
    return SFRADIO.available;
  },

  sf_radio_pick__deps: ['$SFRADIO'],
  sf_radio_pick__sig: 'v',
  sf_radio_pick: () => {
    const round = ++SFRADIO.round;
    const settle = (choice, device) => {
      if (round !== SFRADIO.round) {
        return;
      }
      SFRADIO.choice = choice;
      if (device) {
        SFRADIO.device = device;
      }
    };
    const refused = (error) => settle(error && error.name === 'NotFoundError' ? 3 : 4);
    SFRADIO.choice = 1;
    try {
      navigator.bluetooth
        .requestDevice({ filters: [{ services: [SFRADIO.service] }] })
        .then((device) => settle(2, device), refused);
    } catch (error) {
      refused(error);
    }
  },

  sf_radio_picked__deps: ['$SFRADIO'],
  sf_radio_picked__sig: 'i',
  sf_radio_picked: () => {
    const choice = SFRADIO.choice;
    if (choice > 1) {
      SFRADIO.choice = 0;
    }
    return choice;
  },

  sf_radio_execute__deps: ['$SFRADIO'],
  sf_radio_execute__sig: 'vpi',
  sf_radio_execute: (data, length) => SFRADIO.execute(HEAPU8.slice(data, data + length)),

  sf_radio_poll__deps: ['$SFRADIO'],
  sf_radio_poll__sig: 'ipi',
  sf_radio_poll: (buffer, capacity) => {
    const length = SFRADIO.events.reduce((total, record) => total + record.length, 0);
    if (length > capacity) {
      return length;
    }
    let offset = buffer;
    for (const record of SFRADIO.events) {
      HEAPU8.set(record, offset);
      offset += record.length;
    }
    SFRADIO.events.length = 0;
    return length;
  },

  sf_net_poll__deps: ['$SFNET', '$lengthBytesUTF8', '$stringToUTF8'],
  sf_net_poll__sig: 'ipi',
  sf_net_poll: (buffer, capacity) => {
    const event = SFNET.events[SFNET.head];
    if (!event) {
      return 0;
    }
    const payload = event.payload;
    const text = typeof payload === 'string';
    const bytes = payload === null || text ? null : new Uint8Array(payload);
    const length = text ? lengthBytesUTF8(payload) : bytes ? bytes.length : 0;
    const required = SFNET.headerSize + length + 1;
    if (required > capacity) {
      return required;
    }
    SFNET.shift();
    const header = new DataView(HEAPU8.buffer, buffer, SFNET.headerSize);
    header.setUint32(0, event.kind, true);
    header.setUint32(4, event.handle, true);
    header.setInt32(8, event.value, true);
    header.setUint32(12, length, true);
    const body = buffer + SFNET.headerSize;
    if (text) {
      stringToUTF8(payload, body, length + 1);
    } else {
      if (bytes) {
        HEAPU8.set(bytes, body);
      }
      HEAPU8[body + length] = 0;
    }
    return required;
  },
});
