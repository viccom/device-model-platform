(function () {
  const ICONS = {
    dashboard: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
    box: '<path d="M21 8 12 3 3 8v8l9 5 9-5V8Z"/><path d="m3 8 9 5 9-5"/><path d="M12 13v8"/>',
    layers: '<path d="m12 3 9 5-9 5-9-5 9-5Z"/><path d="m3 13 9 5 9-5"/>',
    vendor: '<path d="M4 21V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16"/><path d="M16 9h4v12"/><path d="M8 7h4M8 11h4M8 15h4"/>',
    tag: '<path d="M20 13 13 20a2 2 0 0 1-3 0L3 13V4h9l8 8a2 2 0 0 1 0 1Z"/><circle cx="8" cy="8" r="1"/>',
    file: '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/>',
    users: '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>',
    activity: '<path d="M3 12h4l2-7 4 14 2-7h6"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/>',
    moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8Z"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>',
    back: '<path d="M19 12H5M12 19l-7-7 7-7"/>',
    check: '<path d="m5 12 4 4L19 6"/>',
    alert: '<path d="M12 9v4M12 17h.01"/><path d="M10.3 3.9 2.8 17a2 2 0 0 0 1.7 3h15a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z"/>',
    chevron: '<path d="m9 18 6-6-6-6"/>',
    refresh: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
    shield: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z"/>',
    x: '<path d="M18 6 6 18M6 6l12 12"/>',
    database: '<ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v14c0 1.66 3.58 3 8 3s8-1.34 8-3V5"/><path d="M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3"/>',
    download: '<path d="M12 3v12M7 10l5 5 5-5M5 21h14"/>',
    pulse: '<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>'
  };

  function icon(name, cls) {
    const path = ICONS[name] || '';
    return `<svg class="${cls || 'icon'}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
  }

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  const STATUS_LABELS = {
    draft: '草稿',
    published: '已发布',
    retired: '已退役',
    active: '启用',
    deprecated: '弃用',
    disabled: '已禁用'
  };

  function badge(status, text) {
    const key = String(status || 'retired').toLowerCase();
    const cls = ['draft', 'published', 'retired', 'active', 'deprecated', 'error', 'info'].includes(key)
      ? key
      : 'retired';
    return `<span class="badge badge-${cls}">${esc(text || STATUS_LABELS[key] || key)}</span>`;
  }

  function roleBadge(role) {
    const cls = role === 'admin' ? 'info' : role === 'editor' ? 'draft' : 'retired';
    return `<span class="badge badge-${cls} badge-plain">${esc(role)}</span>`;
  }

  function toast(message) {
    const root = document.getElementById('toast-root');
    if (!root) return;
    const node = document.createElement('div');
    node.className = 'toast';
    node.textContent = message;
    root.appendChild(node);
    setTimeout(function () {
      node.remove();
    }, 2600);
  }

  function copy(text, label) {
    const value = String(text || '');
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(value).then(
        function () { toast((label || '内容') + '已复制'); },
        function () { fallbackCopy(value, label); }
      );
    } else {
      fallbackCopy(value, label);
    }
  }

  function fallbackCopy(value, label) {
    const area = document.createElement('textarea');
    area.value = value;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand('copy');
      toast((label || '内容') + '已复制');
    } catch (error) {
      toast('复制失败，请手动选择');
    }
    area.remove();
  }

  function shortHash(hash) {
    if (!hash) return '—';
    if (hash.length <= 26) return hash;
    return hash.slice(0, 18) + '…' + hash.slice(-8);
  }

  function roleAllows(role, required) {
    const rank = { viewer: 0, editor: 1, admin: 2 };
    return (rank[role] || 0) >= (rank[required] || 0);
  }

  window.DMP_UI = { icon: icon, esc: esc, badge: badge, roleBadge: roleBadge, toast: toast, copy: copy, shortHash: shortHash, roleAllows: roleAllows };
})();
