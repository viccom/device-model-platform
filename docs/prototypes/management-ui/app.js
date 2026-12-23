(function () {
  const DATA = window.DMP_DATA;
  const UI = window.DMP_UI;
  const VIEWS = window.DMP_VIEWS;
  const { icon, esc } = UI;

  const state = {
    view: 'overview',
    role: 'admin',
    currentUser: 'bootstrap',
    theme: 'light',
    modelCode: 'acme-dtz341',
    revision: 3,
    modelTab: 'versions',
    versionTab: 'tags',
    locateQuery: '',
    modelQuery: '',
    modelStatus: 'all',
    modelVendor: 'all',
    projectionKey: 'rs-iot-edge@3',
    auditActor: 'all',
    auditAction: '',
    paletteOpen: false,
    paletteQuery: '',
    paletteIndex: 0,
    focusLocate: false
  };

  const NAV_GROUPS = [
    {
      label: '工作台',
      items: [
        { id: 'overview', label: '总览', icon: 'dashboard' },
        { id: 'locate', label: '定位型号', icon: 'search' }
      ]
    },
    {
      label: '目录',
      items: [
        { id: 'models', label: '型号', icon: 'box', count: DATA.models.length },
        { id: 'vendors', label: '厂商', icon: 'vendor', count: DATA.vendors.length },
        { id: 'categories', label: '品类', icon: 'tag', count: DATA.categories.length },
        { id: 'projections', label: '投影', icon: 'layers', count: DATA.projections.length },
        { id: 'documents', label: '资料', icon: 'file', count: DATA.documents.length }
      ]
    },
    {
      label: '治理',
      items: [
        { id: 'users', label: '用户与权限', icon: 'users', count: DATA.users.length },
        { id: 'audit', label: '审计', icon: 'activity' }
      ]
    }
  ];

  function can(required) {
    return UI.roleAllows(state.role, required);
  }

  function viewTitle() {
    const titles = {
      overview: '总览', locate: '定位型号', models: '型号', projections: '投影',
      documents: '资料', users: '用户与权限', audit: '审计', vendors: '厂商', categories: '品类'
    };
    if (state.view === 'model') return state.modelCode;
    if (state.view === 'version') return state.modelCode + '@' + state.revision;
    return titles[state.view] || '总览';
  }

  function activeNav() {
    if (state.view === 'model' || state.view === 'version') return 'models';
    return state.view;
  }

  function renderSidebar() {
    const groups = NAV_GROUPS.map(function (group) {
      const items = group.items.map(function (item) {
        const active = activeNav() === item.id ? ' active' : '';
        return '<button class="nav-item' + active + '" data-nav="' + item.id + '">' + icon(item.icon) +
          '<span class="label">' + esc(item.label) + '</span>' +
          (item.count != null ? '<span class="count">' + item.count + '</span>' : '') + '</button>';
      }).join('');
      return '<div class="nav-section">' + esc(group.label) + '</div>' + items;
    }).join('');
    return '<aside class="sidebar"><div class="brand"><div class="brand-mark">DMP</div>' +
      '<div class="brand-text"><div class="brand-title">Device Model Platform</div><div class="brand-sub"><span class="env-dot"></span>DEV · 静态原型</div></div></div>' +
      '<nav class="nav" aria-label="主导航">' + groups + '</nav>' +
      '<div class="sidebar-footer"><div>角色：<strong>' + esc(state.role) + '</strong></div><div>协议：REST /api/v1</div><div>版本：v0.1.0 原型</div></div></aside>';
  }

  function renderTopbar() {
    const roleOptions = ['admin', 'editor', 'viewer'].map(function (role) {
      return '<option value="' + role + '"' + (state.role === role ? ' selected' : '') + '>' + role.charAt(0).toUpperCase() + role.slice(1) + '</option>';
    }).join('');
    const initials = state.role === 'admin' ? 'BO' : state.role === 'editor' ? 'ZW' : 'DS';
    const themeIcon = state.theme === 'light' ? 'moon' : 'sun';
    return '<header class="topbar"><div class="topbar-title">' + esc(viewTitle()) + '</div><div class="topbar-spacer"></div>' +
      '<button class="search-trigger" data-action="open-palette" aria-label="打开全局搜索">' + icon('search') + '<span>搜索型号、页面或操作…</span><kbd>⌘K</kbd></button>' +
      '<button class="icon-btn" data-action="toggle-theme" aria-label="切换深浅色">' + icon(themeIcon) + '</button>' +
      '<select id="role-select" class="role-select" aria-label="演示角色">' + roleOptions + '</select>' +
      '<div class="avatar" title="当前演示用户">' + initials + '</div></header>';
  }

  function render() {
    document.documentElement.dataset.theme = state.theme;
    const app = document.getElementById('app');
    app.innerHTML = '<div class="app-shell">' + renderSidebar() + '<div class="main">' + renderTopbar() +
      '<main class="view"><div class="view-inner">' + VIEWS.renderView(state) + '</div></main></div></div>';
    if (state.focusLocate) {
      state.focusLocate = false;
      const input = document.getElementById('locate-input');
      if (input) input.focus();
    }
  }

  function openModel(code) {
    state.modelCode = code;
    state.modelTab = 'versions';
    state.view = 'model';
    closePalette();
    render();
  }

  function openVersion(code, revision) {
    state.modelCode = code;
    state.revision = Number(revision);
    state.versionTab = 'tags';
    state.view = 'version';
    closePalette();
    render();
  }

  function randomHex(length) {
    const bytes = new Uint8Array(Math.ceil(length / 2));
    if (window.crypto && window.crypto.getRandomValues) window.crypto.getRandomValues(bytes);
    else for (let i = 0; i < bytes.length; i += 1) bytes[i] = Math.floor(Math.random() * 256);
    return Array.prototype.map.call(bytes, function (byte) { return byte.toString(16).padStart(2, '0'); }).join('').slice(0, length);
  }

  function nowText() {
    const date = new Date();
    const pad = function (value) { return String(value).padStart(2, '0'); };
    return date.getFullYear() + '-' + pad(date.getMonth() + 1) + '-' + pad(date.getDate()) + ' ' + pad(date.getHours()) + ':' + pad(date.getMinutes());
  }

  function publishVersion() {
    if (!can('admin')) { UI.toast('需要 admin 角色才能发布'); return; }
    const model = VIEWS.getModel(state.modelCode);
    const version = VIEWS.getVersion(model, state.revision);
    if (version.status !== 'draft') { UI.toast('只有草稿版本可以发布'); return; }
    if (!window.confirm('确认发布 ' + model.model_code + '@' + version.revision + '？发布后内容不可变。')) return;
    version.status = 'published';
    version.published_at = nowText();
    version.updated_at = version.published_at;
    version.hash = 'sha256:' + randomHex(64);
    UI.toast('已发布 ' + model.model_code + '@' + version.revision);
    render();
  }

  function retireVersion() {
    if (!can('admin')) { UI.toast('需要 admin 角色才能退役'); return; }
    const model = VIEWS.getModel(state.modelCode);
    const version = VIEWS.getVersion(model, state.revision);
    if (version.status !== 'published') { UI.toast('只有已发布版本可以退役'); return; }
    if (!window.confirm('确认退役 ' + model.model_code + '@' + version.revision + '？rs-iot 侧按引用守卫决定能否删除。')) return;
    version.status = 'retired';
    version.updated_at = nowText();
    UI.toast('已退役 ' + model.model_code + '@' + version.revision);
    render();
  }

  function downloadBundle() {
    const model = VIEWS.getModel(state.modelCode);
    const json = JSON.stringify(VIEWS.buildBundle(model, state.projectionKey), null, 2);
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = state.projectionKey.replace(/[@.]/g, '-') + '-bundle.json';
    link.click();
    URL.revokeObjectURL(url);
    UI.toast('Bundle 已下载');
  }

  function quickLocate() {
    const input = document.getElementById('quick-locate-input');
    const value = input ? input.value.trim() : '';
    if (!value) { UI.toast('请输入候选键'); return; }
    state.locateQuery = value;
    state.view = 'locate';
    state.focusLocate = true;
    render();
  }

  function handleAction(action, element) {
    if (action === 'toggle-theme') { state.theme = state.theme === 'light' ? 'dark' : 'light'; render(); return; }
    if (action === 'open-palette') { openPalette(); return; }
    if (action === 'quick-locate') { quickLocate(); return; }
    if (action === 'copy') {
      const value = element.dataset.copy || '';
      if (!value) { UI.toast('该内容尚未生成'); return; }
      UI.copy(value, element.dataset.label || '内容');
      return;
    }
    if (action === 'publish') { publishVersion(); return; }
    if (action === 'retire') { retireVersion(); return; }
    if (action === 'download') { downloadBundle(); return; }
    if (action === 'rotate-token') { UI.toast('Token 已轮换：新 token 仅显示一次（原型演示）'); return; }
    if (action === 'toggle-user') {
      const userId = element.dataset.user;
      const user = DATA.users.find(function (item) { return item.user_id === userId; });
      if (!user) return;
      if (user.user_id === state.currentUser) { UI.toast('不能禁用当前登录用户'); return; }
      user.disabled = !user.disabled;
      UI.toast(user.disabled ? '已禁用 ' + userId : '已启用 ' + userId);
      render();
      return;
    }
    if (action === 'new-model' || action === 'new-draft' || action === 'new-projection' || action === 'new-document' || action === 'new-user') {
      UI.toast('原型演示：打开新建表单（实现阶段接入 REST API）');
      return;
    }
    if (action === 'close-palette') { closePalette(); }
  }

  function bindAppEvents() {
    const app = document.getElementById('app');
    app.addEventListener('click', function (event) {
      const target = event.target.closest('[data-nav],[data-open-model],[data-open-version],[data-model-tab],[data-version-tab],[data-sample],[data-action],[data-select-projection]');
      if (!target) return;
      if (target.dataset.nav) {
        state.view = target.dataset.nav;
        if (state.view === 'locate') state.focusLocate = true;
        render();
        return;
      }
      if (target.dataset.openModel) { openModel(target.dataset.openModel); return; }
      if (target.dataset.openVersion) {
        const parts = target.dataset.openVersion.split(':');
        openVersion(parts[0], parts[1]);
        return;
      }
      if (target.dataset.modelTab) { state.modelTab = target.dataset.modelTab; render(); return; }
      if (target.dataset.versionTab) { state.versionTab = target.dataset.versionTab; render(); return; }
      if (target.dataset.sample) {
        state.locateQuery = target.dataset.sample;
        state.view = 'locate';
        state.focusLocate = true;
        render();
        return;
      }
      if (target.dataset.selectProjection) { state.projectionKey = target.dataset.selectProjection; render(); return; }
      if (target.dataset.action) handleAction(target.dataset.action, target);
    });

    app.addEventListener('change', function (event) {
      const target = event.target;
      if (target.id === 'role-select') {
        state.role = target.value;
        state.currentUser = state.role === 'admin' ? 'bootstrap' : state.role === 'editor' ? 'zhang.wei' : 'dashboard';
        UI.toast('已切换演示角色：' + state.role);
        render();
        return;
      }
      if (target.id === 'model-status') { state.modelStatus = target.value; render(); return; }
      if (target.id === 'model-vendor') { state.modelVendor = target.value; render(); return; }
      if (target.id === 'model-bundle-projection') {
        state.projectionKey = target.value;
        const preview = document.getElementById('model-bundle-preview');
        const model = VIEWS.getModel(state.modelCode);
        if (preview) preview.textContent = JSON.stringify(VIEWS.buildBundle(model, state.projectionKey), null, 2);
        return;
      }
      if (target.id === 'audit-actor') {
        state.auditActor = target.value;
        const body = document.getElementById('audit-body');
        if (body) body.innerHTML = VIEWS.renderAuditRows(state);
      }
    });

    app.addEventListener('input', function (event) {
      const target = event.target;
      if (target.id === 'locate-input') {
        state.locateQuery = target.value;
        const results = document.getElementById('locate-results');
        if (results) results.innerHTML = VIEWS.renderLocateResults(state);
        return;
      }
      if (target.id === 'model-search') {
        state.modelQuery = target.value;
        const rows = VIEWS.renderModelsRows(state);
        const body = document.getElementById('models-table-body');
        const count = document.getElementById('models-count');
        if (body) body.innerHTML = rows.html;
        if (count) count.textContent = rows.count + ' 个型号';
        return;
      }
      if (target.id === 'audit-action') {
        state.auditAction = target.value;
        const body = document.getElementById('audit-body');
        if (body) body.innerHTML = VIEWS.renderAuditRows(state);
      }
    });

    app.addEventListener('keydown', function (event) {
      if (event.target.id === 'quick-locate-input' && event.key === 'Enter') {
        event.preventDefault();
        quickLocate();
      }
    });
  }

  function paletteItems() {
    const query = state.paletteQuery.trim().toLowerCase();
    const pages = [
      ['overview', '总览', 'dashboard'], ['locate', '定位型号', 'search'], ['models', '型号', 'box'],
      ['projections', '投影', 'layers'], ['documents', '资料', 'file'], ['users', '用户与权限', 'users'], ['audit', '审计', 'activity']
    ];
    const items = [];
    pages.forEach(function (page) {
      if (!query || page[1].toLowerCase().indexOf(query) >= 0 || page[0].indexOf(query) >= 0) {
        items.push({ kind: 'page', id: page[0], title: page[1], sub: '页面', icon: page[2] });
      }
    });
    DATA.models.forEach(function (model) {
      const haystack = (model.model_code + ' ' + model.model_no + ' ' + model.name + ' ' + model.vendor_name).toLowerCase();
      if (!query || haystack.indexOf(query) >= 0) {
        items.push({ kind: 'model', id: model.model_code, title: model.model_code, sub: model.name + ' · ' + model.vendor_name, icon: 'box' });
      }
    });
    return items;
  }

  function renderPalette() {
    const root = document.getElementById('palette-root');
    if (!state.paletteOpen) { root.innerHTML = ''; return; }
    const items = paletteItems();
    if (state.paletteIndex >= items.length) state.paletteIndex = Math.max(0, items.length - 1);
    const list = items.length ? items.map(function (item, index) {
      return '<div class="palette-item' + (index === state.paletteIndex ? ' selected' : '') + '" data-palette-kind="' + item.kind + '" data-palette-id="' + esc(item.id) + '" data-palette-index="' + index + '">' +
        icon(item.icon) + '<div><div>' + esc(item.title) + '</div><div class="muted" style="font-size:11px">' + esc(item.sub) + '</div></div>' +
        '<span class="kbd">' + (item.kind === 'model' ? '打开型号' : '跳转') + '</span></div>';
    }).join('') : '<div class="empty-state">没有匹配项</div>';
    root.innerHTML = '<div class="palette-backdrop" id="palette-backdrop"><div class="palette" role="dialog" aria-modal="true" aria-label="命令面板">' +
      '<input id="palette-input" class="palette-input" value="' + esc(state.paletteQuery) + '" placeholder="搜索型号、页面或操作…" />' +
      '<div class="palette-list" id="palette-list">' + list + '</div>' +
      '<div class="palette-foot"><span>↑↓ 选择</span><span>Enter 打开</span><span>Esc 关闭</span></div></div></div>';
    const input = document.getElementById('palette-input');
    if (input) {
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
    }
  }

  function openPalette() {
    state.paletteOpen = true;
    state.paletteQuery = '';
    state.paletteIndex = 0;
    renderPalette();
  }

  function closePalette() {
    state.paletteOpen = false;
    const root = document.getElementById('palette-root');
    if (root) root.innerHTML = '';
  }

  function choosePaletteItem(kind, id) {
    closePalette();
    if (kind === 'model') openModel(id);
    else { state.view = id; if (id === 'locate') state.focusLocate = true; render(); }
  }

  function bindPaletteEvents() {
    document.getElementById('palette-root').addEventListener('click', function (event) {
      if (event.target.id === 'palette-backdrop') { closePalette(); return; }
      const item = event.target.closest('[data-palette-kind]');
      if (!item) return;
      choosePaletteItem(item.dataset.paletteKind, item.dataset.paletteId);
    });
    document.getElementById('palette-root').addEventListener('input', function (event) {
      if (event.target.id !== 'palette-input') return;
      state.paletteQuery = event.target.value;
      state.paletteIndex = 0;
      renderPalette();
      const input = document.getElementById('palette-input');
      if (input) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    });
    document.getElementById('palette-root').addEventListener('keydown', function (event) {
      if (event.target.id !== 'palette-input') return;
      const items = paletteItems();
      if (event.key === 'ArrowDown') { event.preventDefault(); state.paletteIndex = Math.min(items.length - 1, state.paletteIndex + 1); renderPalette(); }
      else if (event.key === 'ArrowUp') { event.preventDefault(); state.paletteIndex = Math.max(0, state.paletteIndex - 1); renderPalette(); }
      else if (event.key === 'Enter') {
        event.preventDefault();
        const item = items[state.paletteIndex];
        if (item) choosePaletteItem(item.kind, item.id);
      } else if (event.key === 'Escape') { event.preventDefault(); closePalette(); }
    });
  }

  document.addEventListener('keydown', function (event) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      if (state.paletteOpen) closePalette(); else openPalette();
    } else if (event.key === 'Escape' && state.paletteOpen) {
      closePalette();
    }
  });

  bindAppEvents();
  bindPaletteEvents();
  render();
})();
