(function () {
  const DATA = window.DMP_DATA;
  const UI = window.DMP_UI;
  const { icon, esc, badge, roleBadge, shortHash } = UI;

  const MATCH_LABELS = {
    model_code: '型号编码',
    model_no: '厂商型号',
    identifier: '标准码 / 候选键',
    alias: '别名',
    oem: 'OEM 等价',
    name: '名称 / 描述'
  };

  function can(state, required) {
    return UI.roleAllows(state.role, required);
  }

  function getModel(code) {
    return DATA.models.find(function (model) { return model.model_code === code; }) || DATA.models[0];
  }

  function getVersion(model, revision) {
    return model.versions.find(function (version) { return version.revision === Number(revision); }) || model.versions[0];
  }

  function latestPublished(model) {
    return model.versions
      .filter(function (version) { return version.status === 'published'; })
      .sort(function (a, b) { return b.revision - a.revision; })[0] || null;
  }

  function normalizeSearch(value) {
    return String(value || '').toLowerCase().replace(/[\s_\-]+/g, '');
  }

  function searchModels(query) {
    const text = String(query || '').trim();
    if (!text) return null;
    const normalized = normalizeSearch(text);
    const lower = text.toLowerCase();
    const exact = [];
    const fuzzy = [];
    DATA.models.forEach(function (model) {
      let matchedOn = null;
      let score = 0;
      if (model.model_code === lower) { matchedOn = 'model_code'; score = 1.0; }
      else if (normalizeSearch(model.model_no) === normalized) { matchedOn = 'model_no'; score = 0.96; }
      else if (model.identifiers.some(function (id) { return normalizeSearch(id.value) === normalized; })) { matchedOn = 'identifier'; score = 0.95; }
      else if (model.aliases.some(function (alias) { return normalizeSearch(alias) === normalized; })) { matchedOn = 'alias'; score = 0.9; }
      else if (model.oem_equivalents.some(function (oem) { return normalizeSearch(oem) === normalized; })) { matchedOn = 'oem'; score = 0.8; }
      if (matchedOn) {
        exact.push({ model: model, matchedOn: matchedOn, score: score });
        return;
      }
      const haystack = [model.model_code, model.model_no, model.name, model.desc, model.vendor_name]
        .concat(model.aliases)
        .concat(model.identifiers.map(function (id) { return id.value; }))
        .map(normalizeSearch)
        .join('|');
      if (normalized && haystack.indexOf(normalized) >= 0) {
        fuzzy.push({ model: model, matchedOn: 'name', score: 0.5 });
      }
    });
    const matches = exact.length ? exact : fuzzy;
    matches.sort(function (a, b) { return b.score - a.score || a.model.model_code.localeCompare(b.model.model_code); });
    return {
      status: matches.length === 0 ? 'none' : matches.length === 1 ? 'unique' : 'ambiguous',
      matches: matches,
      total: matches.length
    };
  }

  function buildBundle(model, projectionKey) {
    const version = latestPublished(model);
    const revision = version ? version.revision : model.versions[0].revision;
    return {
      schema: 1,
      projection: projectionKey || 'rs-iot-edge@3',
      generated_at: '2026-12-23T10:40:00Z',
      models: [{
        model_id: model.model_code + '@' + revision,
        vendor: model.vendor_name,
        model_no: model.model_no,
        category: model.category_name,
        params: ['base'],
        tags: model.tags.map(function (tag) {
          return {
            name: tag.name,
            semantic: tag.semantic,
            data_type: tag.data_type,
            unit: tag.unit || undefined,
            rw: tag.rw,
            addr: tag.addr,
            props: tag.props ? { history: true } : undefined
          };
        }),
        comm_profiles: version && version.comm_profiles ? version.comm_profiles : [],
        provenance: {
          source: 'platform',
          source_id: model.model_code,
          source_version: version ? version.label : 'draft',
          source_revision: revision,
          projection: projectionKey || 'rs-iot-edge@3',
          synced_at: 1798025523,
          content_hash: version && version.hash ? version.hash : 'sha256:（发布后生成）'
        }
      }]
    };
  }

  function renderHeader(title, sub, actions) {
    return '<div class="page-header"><div><h1>' + esc(title) + '</h1>' +
      (sub ? '<p class="page-sub">' + esc(sub) + '</p>' : '') +
      '</div><div class="page-actions">' + (actions || '') + '</div></div>';
  }

  function renderEmpty(iconName, title, sub) {
    return '<div class="empty-state">' + icon(iconName) +
      '<div class="empty-title">' + esc(title) + '</div><div>' + esc(sub || '') + '</div></div>';
  }

  function renderOverview(state) {
    const publishedVersions = DATA.models.reduce(function (sum, model) {
      return sum + model.versions.filter(function (v) { return v.status === 'published'; }).length;
    }, 0);
    const drafts = [];
    DATA.models.forEach(function (model) {
      model.versions.forEach(function (version) {
        if (version.status === 'draft') drafts.push({ model: model, version: version });
      });
    });
    const auditRows = DATA.audit.slice(0, 5).map(function (row) {
      return '<tr><td class="nowrap muted">' + esc(row.ts) + '</td><td>' + esc(row.actor) + '</td>' +
        '<td class="mono">' + esc(row.action) + '</td><td class="mono">' + esc(row.entity) + '</td></tr>';
    }).join('');
    const draftRows = drafts.map(function (entry) {
      return '<tr class="clickable" data-open-version="' + esc(entry.model.model_code) + ':' + entry.version.revision + '">' +
        '<td><div class="mono">' + esc(entry.model.model_code) + '</div><div class="muted">' + esc(entry.model.name) + '</div></td>' +
        '<td>' + badge('draft') + '</td><td class="muted">' + esc(entry.version.label) + '</td>' +
        '<td class="muted nowrap">' + esc(entry.version.updated_at) + '</td></tr>';
    }).join('');

    return renderHeader('总览', '设备型号目录的健康状态、待办与最近操作。',
      '<button class="btn" data-nav="locate">' + icon('search') + '定位型号</button>') +
      '<div class="stat-grid">' +
        '<div class="card stat-card"><div class="stat-label">' + icon('box') + '型号</div><div class="stat-value">' + DATA.models.length + '</div><div class="stat-foot">' + DATA.vendors.length + ' 家厂商 · ' + DATA.categories.length + ' 个品类</div></div>' +
        '<div class="card stat-card"><div class="stat-label">' + icon('layers') + '已发布版本</div><div class="stat-value">' + publishedVersions + '</div><div class="stat-foot"><span class="stat-trend">+2</span> 本周</div></div>' +
        '<div class="card stat-card"><div class="stat-label">' + icon('file') + '待发布草稿</div><div class="stat-value">' + drafts.length + '</div><div class="stat-foot">需要 admin 审核发布</div></div>' +
        '<div class="card stat-card"><div class="stat-label">' + icon('tag') + '命名投影</div><div class="stat-value">' + DATA.projections.length + '</div><div class="stat-foot">rs-iot-edge@3 正在使用</div></div>' +
      '</div>' +
      '<div class="card" style="margin-bottom:16px"><div class="card-header"><div><div class="card-title">快速定位</div><div class="card-sub">型号编码、厂商型号、标准码、别名或 OEM 等价均可</div></div></div>' +
        '<div class="card-body"><div class="search-row"><input id="quick-locate-input" class="input input-lg" placeholder="例如 DTZ341 / 6951234567890 / DTZ-341" aria-label="快速定位型号" /><button class="btn btn-primary" data-action="quick-locate">' + icon('search') + '定位</button></div>' +
        '<div class="search-row" style="margin-top:10px"><span class="muted">示例：</span>' +
        '<button class="chip" data-sample="dtz">dtz（多候选）</button><button class="chip" data-sample="dtz341">dtz341（唯一）</button><button class="chip" data-sample="6951234567890">GTIN</button><button class="chip" data-sample="xyz">未命中</button></div></div></div>' +
      '<div class="card" style="margin-bottom:16px"><div class="health-strip">' +
        '<div class="health-item"><span class="dot"></span>API <strong>' + DATA.health.api + '</strong></div>' +
        '<div class="health-item"><span class="dot"></span>数据库 <strong>' + DATA.health.db + '</strong></div>' +
        '<div class="health-item"><span class="dot"></span>默认投影 <strong class="mono">' + DATA.health.sync + '</strong></div>' +
        '<div class="health-item"><span class="dot"></span>指标 <strong>' + DATA.health.metrics + '</strong></div>' +
        '<div class="health-item muted">/healthz · /readyz · /metrics</div></div></div>' +
      '<div class="grid-2"><div class="card"><div class="card-header"><div class="card-title">最近审计</div><div class="card-actions"><button class="btn btn-sm btn-ghost" data-nav="audit">全部' + icon('chevron') + '</button></div></div>' +
        '<div class="table-wrap"><table class="data-table"><thead><tr><th>时间</th><th>Actor</th><th>动作</th><th>实体</th></tr></thead><tbody>' + auditRows + '</tbody></table></div></div>' +
        '<div class="card"><div class="card-header"><div class="card-title">待发布草稿</div><div class="card-sub">' + drafts.length + ' 项</div></div>' +
        (drafts.length ? '<div class="table-wrap"><table class="data-table"><thead><tr><th>型号</th><th>状态</th><th>标签</th><th>更新</th></tr></thead><tbody>' + draftRows + '</tbody></table></div>' : renderEmpty('check', '没有待发布草稿', '所有变更都已发布或归档。')) +
        '</div></div>';
  }

  function renderLocate(state) {
    return renderHeader('定位型号', '多候选键检索：精确候选键优先，无命中时回退名称/描述模糊匹配。',
      '<button class="btn" data-nav="models">' + icon('box') + '浏览全部型号</button>') +
      '<div class="card" style="margin-bottom:16px"><div class="card-body">' +
        '<div class="search-row"><input id="locate-input" class="input input-lg" value="' + esc(state.locateQuery) + '" placeholder="型号编码 / 厂商型号 / 条码 / 别名 / OEM 等价" aria-label="检索型号" /></div>' +
        '<div class="search-row" style="margin-top:10px"><span class="muted">示例：</span>' +
        '<button class="chip" data-sample="dtz">dtz</button><button class="chip" data-sample="dtz341">dtz341</button>' +
        '<button class="chip" data-sample="6951234567890">6951234567890</button><button class="chip" data-sample="电表">电表</button><button class="chip" data-sample="xyz">xyz</button></div>' +
      '</div></div>' +
      '<div id="locate-results">' + renderLocateResults(state) + '</div>';
  }

  function renderLocateResults(state) {
    const query = String(state.locateQuery || '').trim();
    if (!query) {
      return '<div class="card">' + renderEmpty('search', '输入一个候选键开始定位', '支持 model_code、厂商型号（model_no）、GTIN/行业标识、别名与 OEM 等价。') + '</div>';
    }
    const result = searchModels(query);
    if (!result || result.status === 'none') {
      return '<div class="banner warning">' + icon('alert') + '未命中任何型号。请检查候选键，或联系管理员建档。</div><div class="card">' + renderEmpty('box', '没有匹配结果', '搜索：' + query) + '</div>';
    }
    const banner = result.status === 'unique'
      ? '<div class="banner info">' + icon('check') + '唯一命中，可直接打开型号档案。</div>'
      : '<div class="banner warning">' + icon('alert') + '多候选（' + result.total + ' 条），请按厂商/型号编码人工确认。</div>';
    const cards = result.matches.map(function (match) {
      const model = match.model;
      const latest = latestPublished(model);
      return '<div class="search-result-card">' +
        '<div class="version-rev">' + esc(model.category_name.slice(0, 1)) + '</div>' +
        '<div class="search-result-main"><div class="search-result-title"><span class="mono">' + esc(model.model_code) + '</span>' +
        badge(model.status) + '</div><div class="search-result-meta">' + esc(model.name) + ' · ' + esc(model.vendor_name) + ' · ' + esc(model.model_no) + ' · ' + esc(model.category_name) + '</div>' +
        '<div class="search-result-meta">命中：' + esc(MATCH_LABELS[match.matchedOn] || match.matchedOn) + ' · <span class="score">score ' + match.score.toFixed(2) + '</span>' +
        (latest ? ' · 最新发布 <span class="mono">@' + latest.revision + '</span>' : ' · 尚无已发布版本') + '</div></div>' +
        '<button class="btn btn-primary" data-open-model="' + esc(model.model_code) + '">打开型号' + icon('chevron') + '</button></div>';
    }).join('');
    return banner + '<div class="card">' + cards + '</div>';
  }

  function renderModels(state) {
    const vendorOptions = ['<option value="all">全部厂商</option>'].concat(DATA.vendors.map(function (vendor) {
      return '<option value="' + esc(vendor.vendor_id) + '"' + (state.modelVendor === vendor.vendor_id ? ' selected' : '') + '>' + esc(vendor.name) + '</option>';
    })).join('');
    const statusOptions = [['all', '全部状态'], ['active', '启用'], ['deprecated', '弃用']].map(function (pair) {
      return '<option value="' + pair[0] + '"' + (state.modelStatus === pair[0] ? ' selected' : '') + '>' + pair[1] + '</option>';
    }).join('');
    const writeBtn = '<button class="btn btn-primary" data-action="new-model"' + (can(state, 'editor') ? '' : ' disabled title="需要 editor 或 admin 角色"') + '>' + icon('plus') + '新建型号</button>';
    return renderHeader('型号', '设备型号档案（型号库，不是设备资产库）。', writeBtn) +
      '<div class="filter-bar"><input id="model-search" class="input" style="min-width:260px" value="' + esc(state.modelQuery) + '" placeholder="搜索型号编码 / 名称 / 厂商…" aria-label="搜索型号" />' +
      '<select id="model-vendor" class="select" aria-label="厂商筛选">' + vendorOptions + '</select>' +
      '<select id="model-status" class="select" aria-label="状态筛选">' + statusOptions + '</select>' +
      '<span class="muted" id="models-count">' + renderModelsRows(state).count + ' 个型号</span></div>' +
      '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>型号编码</th><th>名称 / 厂商</th><th>品类</th><th>最新发布</th><th>状态</th><th>更新时间</th><th></th></tr></thead><tbody id="models-table-body">' + renderModelsRows(state).html + '</tbody></table></div></div>';
  }

  function renderModelsRows(state) {
    const query = normalizeSearch(state.modelQuery);
    const rows = DATA.models.filter(function (model) {
      if (state.modelStatus !== 'all' && model.status !== state.modelStatus) return false;
      if (state.modelVendor !== 'all' && model.vendor_id !== state.modelVendor) return false;
      if (!query) return true;
      return [model.model_code, model.model_no, model.name, model.vendor_name, model.category_name]
        .map(normalizeSearch).join('|').indexOf(query) >= 0;
    });
    const html = rows.map(function (model) {
      const latest = latestPublished(model);
      return '<tr class="clickable" data-open-model="' + esc(model.model_code) + '">' +
        '<td class="mono">' + esc(model.model_code) + '</td>' +
        '<td><div>' + esc(model.name) + '</div><div class="muted">' + esc(model.vendor_name) + ' · ' + esc(model.model_no) + '</div></td>' +
        '<td>' + esc(model.category_name) + '</td>' +
        '<td>' + (latest ? '<span class="mono">@' + latest.revision + '</span>' : '<span class="muted">—</span>') + '</td>' +
        '<td>' + badge(model.status) + '</td>' +
        '<td class="muted nowrap">' + esc(model.updated_at) + '</td>' +
        '<td class="actions"><button class="btn btn-sm btn-ghost">查看' + icon('chevron') + '</button></td></tr>';
    }).join('');
    return { count: rows.length, html: html || '<tr><td colspan="7" class="muted" style="text-align:center;padding:28px">没有匹配的型号</td></tr>' };
  }

  function renderModelDetail(state) {
    const model = getModel(state.modelCode);
    const latest = latestPublished(model);
    const tabs = [
      ['versions', '版本 ' + model.versions.length],
      ['documents', '资料 ' + model.documents.length],
      ['profiles', '业务子集 ' + model.business_profiles.length],
      ['identifiers', '标识与别名'],
      ['bundle', 'Bundle']
    ].map(function (tab) {
      return '<button class="tab' + (state.modelTab === tab[0] ? ' active' : '') + '" data-model-tab="' + tab[0] + '">' + esc(tab[1]) + '</button>';
    }).join('');
    let content = '';
    if (state.modelTab === 'versions') content = renderModelVersions(model);
    else if (state.modelTab === 'documents') content = renderModelDocuments(model);
    else if (state.modelTab === 'profiles') content = renderModelProfiles(model);
    else if (state.modelTab === 'identifiers') content = renderModelIdentifiers(model);
    else content = renderModelBundle(state, model);

    const actions = '<button class="btn" data-model-tab="bundle">' + icon('layers') + '查看 Bundle</button>' +
      '<button class="btn btn-primary" data-action="new-draft"' + (can(state, 'editor') ? '' : ' disabled title="需要 editor 或 admin 角色"') + '>' + icon('plus') + '新建草稿版本</button>';

    return '<div class="crumb"><button data-nav="models">型号</button>' + icon('chevron') + '<span class="mono">' + esc(model.model_code) + '</span></div>' +
      renderHeader(model.model_code, model.name + ' · ' + model.vendor_name + ' · ' + model.category_name,
        badge(model.status) + actions) +
      '<div class="stat-grid">' +
        '<div class="card stat-card"><div class="stat-label">最新已发布</div><div class="stat-value">' + (latest ? '@' + latest.revision : '—') + '</div><div class="stat-foot">' + (latest ? esc(latest.label) : '尚无可消费版本') + '</div></div>' +
        '<div class="card stat-card"><div class="stat-label">版本数</div><div class="stat-value">' + model.versions.length + '</div><div class="stat-foot">草稿 ' + model.versions.filter(function (v) { return v.status === 'draft'; }).length + ' · 已退役 ' + model.versions.filter(function (v) { return v.status === 'retired'; }).length + '</div></div>' +
        '<div class="card stat-card"><div class="stat-label">点位数</div><div class="stat-value">' + model.tags.length + '</div><div class="stat-foot">当前展示模板</div></div>' +
        '<div class="card stat-card"><div class="stat-label">资料</div><div class="stat-value">' + model.documents.length + '</div><div class="stat-foot">外链 + checksum</div></div>' +
      '</div>' +
      '<div class="tabs" role="tablist">' + tabs + '</div>' + content;
  }

  function renderModelVersions(model) {
    const rows = model.versions.slice().sort(function (a, b) { return b.revision - a.revision; }).map(function (version) {
      return '<div class="version-card">' +
        '<div class="version-rev">@' + version.revision + '</div>' +
        '<div style="flex:1;min-width:0"><div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap"><strong>' + esc(version.label) + '</strong>' + badge(version.status) +
        (version.hardware_rev ? '<span class="muted">hw ' + esc(version.hardware_rev) + '</span>' : '') + '</div>' +
        '<div class="muted" style="margin-top:4px">' + version.tags + ' 个点位 · ' + version.params + ' 个参数' +
        (version.published_at ? ' · 发布 ' + esc(version.published_at) : ' · 更新 ' + esc(version.updated_at)) + '</div>' +
        (version.hash ? '<div style="margin-top:6px"><span class="hash">' + esc(shortHash(version.hash)) + '</span></div>' : '<div class="muted" style="margin-top:6px">发布后生成 content_hash</div>') +
        (version.note ? '<div class="muted" style="margin-top:4px">' + esc(version.note) + '</div>' : '') + '</div>' +
        '<button class="btn btn-sm" data-open-version="' + esc(model.model_code) + ':' + version.revision + '">查看' + icon('chevron') + '</button></div>';
    }).join('');
    return '<div class="card">' + rows + '</div>';
  }

  function renderModelDocuments(model) {
    if (!model.documents.length) return '<div class="card">' + renderEmpty('file', '暂无资料', '登记说明书、接线图、协议文档等外链。') + '</div>';
    const rows = model.documents.map(function (doc) {
      return '<tr><td class="mono">' + esc(doc.doc_id) + '</td><td>' + esc(doc.title) + '</td><td>' + esc(doc.doc_type) + '</td><td>' + esc(doc.lang) + '</td>' +
        '<td><a href="' + esc(doc.uri) + '" target="_blank" rel="noreferrer">' + esc(doc.uri) + '</a></td><td class="mono muted">' + esc(doc.checksum) + '</td></tr>';
    }).join('');
    return '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>doc_id</th><th>标题</th><th>类型</th><th>语言</th><th>URI</th><th>checksum</th></tr></thead><tbody>' + rows + '</tbody></table></div></div>';
  }

  function renderModelProfiles(model) {
    if (!model.business_profiles.length) return '<div class="card">' + renderEmpty('layers', '暂无业务子集', '业务子集用于按行业/项目裁剪点位并附加扩展字段。') + '</div>';
    const cards = model.business_profiles.map(function (profile) {
      return '<div class="card"><div class="card-header"><div><div class="card-title">' + esc(profile.name) + '</div><div class="card-sub mono">' + esc(profile.profile_id) + '</div></div></div>' +
        '<div class="card-body"><dl class="kv"><dt>select</dt><dd class="mono">' + esc(profile.select.join(', ')) + '</dd><dt>extend</dt><dd class="mono">' + esc(profile.extend.join(', ') || '—') + '</dd></dl></div></div>';
    }).join('');
    return '<div class="stack">' + cards + '</div>';
  }

  function renderModelIdentifiers(model) {
    const identifiers = model.identifiers.map(function (id) {
      return '<tr><td>' + esc(id.scheme) + '</td><td>' + esc(id.issuer) + '</td><td class="mono">' + esc(id.value) + '</td></tr>';
    }).join('');
    return '<div class="stack">' +
      '<div class="card"><div class="card-header"><div class="card-title">基础标识</div></div><div class="card-body"><div class="meta-grid">' +
      '<div class="meta-item"><div class="meta-label">model_code</div><div class="meta-value mono">' + esc(model.model_code) + '</div></div>' +
      '<div class="meta-item"><div class="meta-label">厂商型号</div><div class="meta-value mono">' + esc(model.model_no) + '</div></div>' +
      '<div class="meta-item"><div class="meta-label">厂商</div><div class="meta-value">' + esc(model.vendor_name) + '</div></div>' +
      '</div></div></div>' +
      '<div class="card"><div class="card-header"><div class="card-title">候选键（identifiers）</div></div><div class="table-wrap"><table class="data-table"><thead><tr><th>scheme</th><th>issuer</th><th>value</th></tr></thead><tbody>' + identifiers + '</tbody></table></div></div>' +
      '<div class="grid-2"><div class="card"><div class="card-header"><div class="card-title">别名</div></div><div class="card-body">' + (model.aliases.map(function (a) { return '<span class="badge badge-info badge-plain" style="margin:2px">' + esc(a) + '</span>'; }).join('') || '<span class="muted">—</span>') + '</div></div>' +
      '<div class="card"><div class="card-header"><div class="card-title">OEM 等价</div></div><div class="card-body">' + (model.oem_equivalents.map(function (o) { return '<span class="badge badge-info badge-plain" style="margin:2px">' + esc(o) + '</span>'; }).join('') || '<span class="muted">—</span>') + '</div></div></div></div>';
  }

  function renderModelBundle(state, model) {
    const options = DATA.projections.map(function (projection) {
      const key = projection.name + '@' + projection.version;
      return '<option value="' + esc(key) + '"' + (state.projectionKey === key ? ' selected' : '') + '>' + esc(key) + ' · ' + esc(projection.status) + '</option>';
    }).join('');
    const json = JSON.stringify(buildBundle(model, state.projectionKey), null, 2);
    return '<div class="card"><div class="card-header"><div><div class="card-title">投影产物预览</div><div class="card-sub">以最新已发布版本编译；真实产物以服务端 bundle 为准</div></div>' +
      '<div class="card-actions"><select id="model-bundle-projection" class="select" aria-label="投影">' + options + '</select>' +
      '<button class="btn btn-sm" data-action="copy" data-copy="' + esc(json) + '" data-label="Bundle JSON">' + icon('copy') + '复制</button></div></div>' +
      '<div class="card-body"><pre class="json-viewer" id="model-bundle-preview">' + esc(json) + '</pre></div></div>';
  }

  function versionJson(model, version) {
    return {
      model_id: model.model_code + '@' + version.revision,
      label: version.label,
      status: version.status,
      hardware_rev: version.hardware_rev || undefined,
      firmware_range: version.firmware_range || undefined,
      params: [{ name: 'base', desc: '寄存器基址', required: true, example: '100' }],
      tags: model.tags,
      comm_profiles: version.comm_profiles || [],
      content_hash: version.hash || null
    };
  }

  function renderVersionDetail(state) {
    const model = getModel(state.modelCode);
    const version = getVersion(model, state.revision);
    const isDraft = version.status === 'draft';
    const isPublished = version.status === 'published';
    const canPublish = can(state, 'admin') && isDraft;
    const canRetire = can(state, 'admin') && isPublished;
    const publishTitle = !can(state, 'admin') ? '需要 admin 角色' : !isDraft ? '只有草稿可发布' : '';
    const retireTitle = !can(state, 'admin') ? '需要 admin 角色' : !isPublished ? '只有已发布版本可退役' : '';
    const json = JSON.stringify(versionJson(model, version), null, 2);
    const tabs = [['tags', '点表'], ['params', '参数'], ['comm', '通讯档案'], ['json', 'JSON']].map(function (tab) {
      return '<button class="tab' + (state.versionTab === tab[0] ? ' active' : '') + '" data-version-tab="' + tab[0] + '">' + tab[1] + '</button>';
    }).join('');
    let content = '';
    if (state.versionTab === 'tags') {
      const rows = model.tags.map(function (tag) {
        return '<tr><td class="mono">' + esc(tag.name) + '</td><td class="mono">' + esc(tag.semantic) + '</td><td>' + esc(tag.data_type) + '</td><td>' + esc(tag.unit || '—') + '</td>' +
          '<td>' + esc(tag.rw) + '</td><td class="mono">' + esc(tag.addr) + '</td><td class="muted">' + esc(tag.props || '—') + '</td></tr>';
      }).join('');
      content = '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>点位</th><th>semantic</th><th>类型</th><th>单位</th><th>读写</th><th>地址模板</th><th>props</th></tr></thead><tbody>' + rows + '</tbody></table></div></div>';
    } else if (state.versionTab === 'params') {
      content = '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>参数</th><th>必填</th><th>示例</th><th>说明</th></tr></thead><tbody><tr><td class="mono">base</td><td>是</td><td class="mono">100</td><td>寄存器基址</td></tr></tbody></table></div></div>';
    } else if (state.versionTab === 'comm') {
      const profiles = version.comm_profiles || [];
      content = profiles.length ? '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>profile_id</th><th>协议</th><th>传输</th><th>串口</th><th>寻址</th><th>能力</th></tr></thead><tbody>' +
        profiles.map(function (profile) {
          return '<tr><td class="mono">' + esc(profile.profile_id) + '</td><td>' + esc(profile.protocol) + '</td><td>' + esc(profile.transport) + '</td><td>' + esc(profile.serial) + '</td><td class="mono">' + esc(profile.addressing) + '</td><td>' + esc(profile.capabilities.join(', ')) + '</td></tr>';
        }).join('') + '</tbody></table></div></div>' : '<div class="card">' + renderEmpty('activity', '该版本没有通讯档案', '可在草稿中补充 Modbus / OPC UA / S7 等通讯描述。') + '</div>';
    } else {
      content = '<div class="card"><div class="card-header"><div class="card-title">版本原始内容（演示）</div><div class="card-actions"><button class="btn btn-sm" data-action="copy" data-copy="' + esc(json) + '" data-label="版本 JSON">' + icon('copy') + '复制</button></div></div><div class="card-body"><pre class="json-viewer">' + esc(json) + '</pre></div></div>';
    }
    return '<div class="crumb"><button data-nav="models">型号</button>' + icon('chevron') + '<button data-open-model="' + esc(model.model_code) + '">' + esc(model.model_code) + '</button>' + icon('chevron') + '<span>@' + version.revision + '</span></div>' +
      renderHeader(model.model_code + '@' + version.revision, version.label + ' · ' + model.name + ' · ' + model.vendor_name,
        badge(version.status) +
        '<button class="btn" data-action="copy" data-copy="' + esc(version.hash || '') + '" data-label="content_hash">' + icon('copy') + '复制 hash</button>' +
        '<button class="btn btn-primary" data-action="publish"' + (canPublish ? '' : ' disabled') + ' title="' + publishTitle + '">' + icon('check') + '发布版本</button>' +
        '<button class="btn btn-danger" data-action="retire"' + (canRetire ? '' : ' disabled') + ' title="' + retireTitle + '">退役</button>') +
      '<div class="meta-grid" style="margin-bottom:14px">' +
        '<div class="meta-item"><div class="meta-label">修订</div><div class="meta-value mono">revision ' + version.revision + '</div></div>' +
        '<div class="meta-item"><div class="meta-label">硬件 rev</div><div class="meta-value mono">' + esc(version.hardware_rev || '—') + '</div></div>' +
        '<div class="meta-item"><div class="meta-label">固件范围</div><div class="meta-value mono">' + esc(version.firmware_range || '—') + '</div></div>' +
        '<div class="meta-item"><div class="meta-label">发布时间</div><div class="meta-value">' + esc(version.published_at || '—') + '</div></div>' +
        '<div class="meta-item"><div class="meta-label">更新时间</div><div class="meta-value">' + esc(version.updated_at) + '</div></div>' +
        '<div class="meta-item"><div class="meta-label">content_hash</div><div class="meta-value mono truncate" title="' + esc(version.hash || '') + '">' + esc(version.hash ? shortHash(version.hash) : '发布后生成') + '</div></div>' +
      '</div>' +
      (isDraft && !can(state, 'admin') ? '<div class="banner warning">' + icon('shield') + '当前角色为 ' + esc(state.role) + '：可编辑草稿，但发布/退役需要 admin。</div>' : '') +
      '<div class="tabs" role="tablist">' + tabs + '</div>' + content;
  }

  function renderProjections(state) {
    const current = DATA.projections.find(function (p) { return p.name + '@' + p.version === state.projectionKey; }) || DATA.projections[0];
    const cards = DATA.projections.map(function (projection) {
      const key = projection.name + '@' + projection.version;
      const active = key === state.projectionKey;
      return '<div class="card" style="' + (active ? 'border-color:var(--primary);box-shadow:0 0 0 1px var(--primary)' : '') + ';cursor:pointer" data-select-projection="' + esc(key) + '">' +
        '<div class="card-header"><div><div class="card-title mono">' + esc(key) + '</div><div class="card-sub">output_schema ' + projection.output_schema + ' · 更新 ' + esc(projection.updated_at) + '</div></div>' +
        '<div class="card-actions">' + badge(projection.status) + '</div></div>' +
        '<div class="card-body"><div class="mono muted" style="font-size:11px">' + esc(projection.rules) + '</div></div></div>';
    }).join('');
    const model = getModel('acme-dtz341');
    const json = JSON.stringify(buildBundle(model, state.projectionKey), null, 2);
    return renderHeader('投影', '命名投影决定消费方拿到哪些字段；同一模型版本 + 投影必须逐字节确定。',
      '<button class="btn" data-action="new-projection"' + (can(state, 'editor') ? '' : ' disabled title="需要 editor 或 admin 角色"') + '>' + icon('plus') + '新建投影</button>') +
      '<div class="grid-2"><div class="stack">' + cards + '</div>' +
      '<div class="card"><div class="card-header"><div><div class="card-title">Bundle 预览</div><div class="card-sub mono">' + esc(current.name + '@' + current.version) + ' · ' + esc(model.model_code) + '</div></div>' +
      '<div class="card-actions"><button class="btn btn-sm" data-action="copy" data-copy="' + esc(json) + '" data-label="Bundle JSON">' + icon('copy') + '复制</button>' +
      '<button class="btn btn-sm" data-action="download" data-label="Bundle JSON">' + icon('download') + '下载</button></div></div>' +
      '<div class="card-body"><pre class="json-viewer">' + esc(json) + '</pre></div></div></div>';
  }

  function renderDocuments(state) {
    const rows = DATA.documents.map(function (doc) {
      return '<tr><td class="mono">' + esc(doc.doc_id) + '</td><td>' + esc(doc.title) + '</td><td>' + esc(doc.doc_type) + '</td><td class="mono">' + esc(doc.owner) + '</td><td>' + esc(doc.lang) + '</td>' +
        '<td><a href="' + esc(doc.uri) + '" target="_blank" rel="noreferrer">' + esc(doc.uri) + '</a></td><td class="mono muted">' + esc(doc.checksum) + '</td></tr>';
    }).join('');
    return renderHeader('资料', '外部资料引用：说明书、接线图、协议文档、认证；平台不托管文件本体。',
      '<button class="btn btn-primary" data-action="new-document"' + (can(state, 'editor') ? '' : ' disabled title="需要 editor 或 admin 角色"') + '>' + icon('plus') + '登记资料</button>') +
      '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>doc_id</th><th>标题</th><th>类型</th><th>owner</th><th>语言</th><th>URI</th><th>checksum</th></tr></thead><tbody>' + rows + '</tbody></table></div></div>';
  }

  function renderUsers(state) {
    const admin = can(state, 'admin');
    const rows = DATA.users.map(function (user) {
      const self = user.user_id === state.currentUser;
      return '<tr><td class="mono">' + esc(user.user_id) + '</td><td>' + esc(user.display_name) + '</td><td>' + roleBadge(user.role) + '</td>' +
        '<td>' + (user.disabled ? badge('disabled') : '<span class="badge badge-active">正常</span>') + '</td><td class="muted">' + esc(user.created_at) + '</td>' +
        '<td class="actions"><button class="btn btn-sm" data-action="rotate-token" data-user="' + esc(user.user_id) + '"' + (admin ? '' : ' disabled title="需要 admin 角色"') + '>轮换 Token</button> ' +
        '<button class="btn btn-sm" data-action="toggle-user" data-user="' + esc(user.user_id) + '"' + (admin && !self ? '' : ' disabled') + '>' + (user.disabled ? '启用' : '禁用') + '</button></td></tr>';
    }).join('');
    return renderHeader('用户与权限', 'Token-based RBAC：viewer 只读、editor 写草稿、admin 发布/退役/管理用户。',
      admin ? '<button class="btn btn-primary" data-action="new-user">' + icon('plus') + '新建用户</button>' : '') +
      (!admin ? '<div class="banner warning">' + icon('shield') + '当前角色为 ' + esc(state.role) + '：用户管理需要 admin。</div>' : '') +
      '<div class="grid-2"><div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>user_id</th><th>显示名</th><th>角色</th><th>状态</th><th>创建</th><th></th></tr></thead><tbody>' + rows + '</tbody></table></div></div>' +
      '<div class="card"><div class="card-header"><div class="card-title">权限矩阵</div></div><div class="table-wrap"><table class="data-table"><thead><tr><th>角色</th><th>读</th><th>写草稿</th><th>发布/退役</th><th>用户/审计</th></tr></thead><tbody>' +
      '<tr><td>' + roleBadge('viewer') + '</td><td>✓</td><td>—</td><td>—</td><td>—</td></tr>' +
      '<tr><td>' + roleBadge('editor') + '</td><td>✓</td><td>✓</td><td>—</td><td>—</td></tr>' +
      '<tr><td>' + roleBadge('admin') + '</td><td>✓</td><td>✓</td><td>✓</td><td>✓</td></tr></tbody></table></div></div></div>';
  }

  function renderAudit(state) {
    const admin = can(state, 'admin');
    const actorOptions = ['<option value="all">全部 actor</option>'].concat(DATA.users.map(function (user) {
      return '<option value="' + esc(user.user_id) + '"' + (state.auditActor === user.user_id ? ' selected' : '') + '>' + esc(user.user_id) + '</option>';
    })).join('');
    return renderHeader('审计', '所有写操作的不可变记录；按实体、动作与 actor 过滤。', '') +
      (!admin ? '<div class="banner warning">' + icon('shield') + '审计查询需要 admin 角色。</div>' : '') +
      '<div class="filter-bar"><select id="audit-actor" class="select" aria-label="actor 过滤">' + actorOptions + '</select>' +
      '<input id="audit-action" class="input" style="min-width:220px" value="' + esc(state.auditAction) + '" placeholder="动作过滤，如 version.publish" aria-label="动作过滤" /></div>' +
      '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>时间</th><th>Actor</th><th>动作</th><th>实体</th><th>详情</th></tr></thead><tbody id="audit-body">' + renderAuditRows(state) + '</tbody></table></div></div>';
  }

  function renderAuditRows(state) {
    const action = String(state.auditAction || '').trim().toLowerCase();
    const rows = DATA.audit.filter(function (row) {
      if (state.auditActor !== 'all' && row.actor !== state.auditActor) return false;
      if (action && row.action.toLowerCase().indexOf(action) < 0) return false;
      return true;
    }).map(function (row) {
      return '<tr><td class="muted nowrap">' + esc(row.ts) + '</td><td>' + esc(row.actor) + '</td><td class="mono">' + esc(row.action) + '</td><td class="mono">' + esc(row.entity) + '</td><td class="muted">' + esc(row.detail) + '</td></tr>';
    }).join('');
    return rows || '<tr><td colspan="5" class="muted" style="text-align:center;padding:28px">没有匹配的审计记录</td></tr>';
  }

  function renderVendors() {
    const rows = DATA.vendors.map(function (vendor) {
      return '<tr><td class="mono">' + esc(vendor.vendor_id) + '</td><td>' + esc(vendor.name) + '</td><td>' + esc(vendor.desc) + '</td><td>' + esc(vendor.aliases.join(', ') || '—') + '</td><td class="num">' + vendor.models + '</td></tr>';
    }).join('');
    return renderHeader('厂商', '厂商主数据与别名。', '') + '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>vendor_id</th><th>名称</th><th>描述</th><th>别名</th><th class="num">型号数</th></tr></thead><tbody>' + rows + '</tbody></table></div></div>';
  }

  function renderCategories() {
    const rows = DATA.categories.map(function (category) {
      return '<tr><td class="mono">' + esc(category.category_id) + '</td><td>' + esc(category.name) + '</td><td>' + esc(category.desc) + '</td><td class="num">' + category.count + '</td></tr>';
    }).join('');
    return renderHeader('品类', '树形品类与语义点目录（原型展示扁平列表）。', '') + '<div class="card"><div class="table-wrap"><table class="data-table"><thead><tr><th>category_id</th><th>名称</th><th>描述</th><th class="num">型号数</th></tr></thead><tbody>' + rows + '</tbody></table></div></div>';
  }

  function renderView(state) {
    if (state.view === 'overview') return renderOverview(state);
    if (state.view === 'locate') return renderLocate(state);
    if (state.view === 'models') return renderModels(state);
    if (state.view === 'model') return renderModelDetail(state);
    if (state.view === 'version') return renderVersionDetail(state);
    if (state.view === 'projections') return renderProjections(state);
    if (state.view === 'documents') return renderDocuments(state);
    if (state.view === 'users') return renderUsers(state);
    if (state.view === 'audit') return renderAudit(state);
    if (state.view === 'vendors') return renderVendors();
    if (state.view === 'categories') return renderCategories();
    return renderOverview(state);
  }

  window.DMP_VIEWS = {
    renderView: renderView,
    renderLocateResults: renderLocateResults,
    renderModelsRows: renderModelsRows,
    renderAuditRows: renderAuditRows,
    buildBundle: buildBundle,
    getModel: getModel,
    getVersion: getVersion,
    latestPublished: latestPublished
  };
})();
