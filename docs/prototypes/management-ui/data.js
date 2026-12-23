window.DMP_DATA = {
  vendors: [
    { vendor_id: "acme", name: "ACME Electric", desc: "工业计量与配电设备", aliases: ["ACME", "ACME 电气"], models: 2 },
    { vendor_id: "siemens", name: "Siemens", desc: "SENTRON 低压配电", aliases: ["西门子"], models: 1 },
    { vendor_id: "schneider", name: "Schneider Electric", desc: "PowerLogic 电能质量", aliases: ["施耐德"], models: 1 },
    { vendor_id: "abl", name: "ABL", desc: "充电与计量设备", aliases: [], models: 1 }
  ],
  categories: [
    { category_id: "meter", name: "电表", desc: "电能计量设备", count: 5 },
    { category_id: "gateway", name: "网关", desc: "协议转换与边缘网关", count: 1 },
    { category_id: "sensor", name: "传感器", desc: "环境与过程量传感器", count: 0 },
    { category_id: "breaker", name: "断路器", desc: "智能断路器", count: 0 }
  ],
  models: [
    {
      model_code: "acme-dtz341",
      vendor_id: "acme",
      vendor_name: "ACME Electric",
      category_id: "meter",
      category_name: "电表",
      model_no: "DTZ341",
      name: "三相多功能电表",
      desc: "支持 Modbus RTU/TCP 的三相四线多功能电表，0.5S 级。",
      status: "active",
      updated_at: "2026-12-23 10:32",
      identifiers: [
        { scheme: "gtin", issuer: "GS1", value: "6951234567890" },
        { scheme: "vendor_model", issuer: "acme", value: "DTZ341" }
      ],
      aliases: ["DTZ-341", "DTZ341"],
      oem_equivalents: ["acme-dtz341-oem"],
      tags: [
        { name: "ua", semantic: "meter.voltage_a", data_type: "f32", unit: "V", rw: "r", addr: "holding:{base}:f32", props: "history / 0.1" },
        { name: "ia", semantic: "meter.current_a", data_type: "f32", unit: "A", rw: "r", addr: "holding:{base}+2:f32", props: "history / 0.01" },
        { name: "energy_import", semantic: "meter.energy_import", data_type: "f64", unit: "kWh", rw: "r", addr: "holding:{base}+10:u32", props: "history / 0.5" },
        { name: "relay", semantic: "meter.relay", data_type: "bool", unit: "", rw: "rw", addr: "coil:{base}+20:bool", props: "history" }
      ],
      versions: [
        {
          revision: 4,
          label: "2027 年款",
          status: "draft",
          hardware_rev: "C",
          firmware_range: ">=2.1",
          published_at: null,
          updated_at: "2026-12-23 09:10",
          hash: null,
          tags: 4,
          params: 1,
          note: "待补充 DLMS 通讯档案"
        },
        {
          revision: 3,
          label: "2026 年款",
          status: "published",
          hardware_rev: "B",
          firmware_range: ">=2.0",
          published_at: "2026-12-23 10:32",
          updated_at: "2026-12-23 10:32",
          hash: "sha256:3440efb798c03ea35fb13d1631cb8f901891ae4ea6997cf76738825a6bc9e38f",
          tags: 4,
          params: 1,
          comm_profiles: [
            { profile_id: "mb-rtu", protocol: "modbus-rtu", transport: "rtu", serial: "9600 8N1", addressing: "unit_id=1", capabilities: ["read", "write"] },
            { profile_id: "mb-tcp", protocol: "modbus-tcp", transport: "tcp", serial: "—", addressing: "unit_id=1", capabilities: ["read", "write"] }
          ]
        },
        {
          revision: 2,
          label: "2025 年款",
          status: "retired",
          hardware_rev: "A",
          firmware_range: ">=1.8",
          published_at: "2025-11-08 14:20",
          updated_at: "2026-04-02 11:00",
          hash: "sha256:9c2f62c1e5f4d1a7b3e8c0f9a1d2e3b4c5d6e7f8091a2b3c4d5e6f708192a3b4",
          tags: 3,
          params: 1,
          comm_profiles: [
            { profile_id: "mb-rtu", protocol: "modbus-rtu", transport: "rtu", serial: "9600 8N1", addressing: "unit_id=1", capabilities: ["read"] }
          ]
        }
      ],
      business_profiles: [
        { profile_id: "billing", name: "计费子集", select: ["tag:ua", "tag:energy_import"], extend: ["tariff: string"] },
        { profile_id: "ops", name: "运维子集", select: ["*"], extend: [] }
      ],
      documents: [
        { doc_id: "doc-dtz341-manual", doc_type: "manual", title: "DTZ341 用户手册", lang: "zh-CN", uri: "https://docs.example.com/dtz341-manual.pdf", checksum: "sha256:6b3f…" },
        { doc_id: "doc-dtz341-wiring", doc_type: "wiring", title: "DTZ341 接线图", lang: "zh-CN", uri: "https://docs.example.com/dtz341-wiring.pdf", checksum: "sha256:a1c9…" }
      ]
    },
    {
      model_code: "acme-dtz341b",
      vendor_id: "acme",
      vendor_name: "ACME Electric",
      category_id: "meter",
      category_name: "电表",
      model_no: "DTZ341B",
      name: "三相多功能电表（增强型）",
      desc: "带谐波分析与双路 RS485 的增强型电表。",
      status: "active",
      updated_at: "2026-11-18 16:05",
      identifiers: [{ scheme: "gtin", issuer: "GS1", value: "6951234567891" }],
      aliases: ["DTZ-341B"],
      oem_equivalents: [],
      tags: [
        { name: "ua", semantic: "meter.voltage_a", data_type: "f32", unit: "V", rw: "r", addr: "holding:{base}:f32", props: "history / 0.1" },
        { name: "thd_a", semantic: "meter.thd_a", data_type: "f32", unit: "%", rw: "r", addr: "holding:{base}+30:f32", props: "history" }
      ],
      versions: [
        { revision: 2, label: "2026 年款", status: "draft", hardware_rev: "B", firmware_range: ">=1.0", published_at: null, updated_at: "2026-12-20 10:00", hash: null, tags: 2, params: 1, note: "等待审核" },
        { revision: 1, label: "2025 年款", status: "published", hardware_rev: "A", firmware_range: ">=1.0", published_at: "2025-11-18 16:05", updated_at: "2025-11-18 16:05", hash: "sha256:5f9e7a1b2c3d4e5f60718293a4b5c6d7e8f90123456789abcdef0123456789ab", tags: 2, params: 1 }
      ],
      business_profiles: [],
      documents: []
    },
    {
      model_code: "siemens-pac3200",
      vendor_id: "siemens",
      vendor_name: "Siemens",
      category_id: "meter",
      category_name: "电表",
      model_no: "7KM PAC3200",
      name: "SENTRON 多功能电表",
      desc: "SENTRON PAC3200 电能测量仪表。",
      status: "active",
      updated_at: "2026-10-02 09:30",
      identifiers: [{ scheme: "vendor_model", issuer: "siemens", value: "7KM PAC3200" }],
      aliases: ["PAC3200"],
      oem_equivalents: [],
      tags: [
        { name: "ua", semantic: "meter.voltage_a", data_type: "f32", unit: "V", rw: "r", addr: "ns=2;s=Voltage.A", props: "history / 0.1" },
        { name: "kw", semantic: "meter.active_power", data_type: "f32", unit: "kW", rw: "r", addr: "ns=2;s=Power.Active", props: "history / 0.05" }
      ],
      versions: [
        { revision: 2, label: "2026 年款", status: "published", hardware_rev: "B", firmware_range: ">=3.0", published_at: "2026-10-02 09:30", updated_at: "2026-10-02 09:30", hash: "sha256:7a8b9c0d1e2f3a4b5c6d7e8f90123456789abcdef0123456789abcdef01234567", tags: 2, params: 0, comm_profiles: [{ profile_id: "ua", protocol: "opcua", transport: "tcp", serial: "—", addressing: "ns=2", capabilities: ["read"] }] }
      ],
      business_profiles: [],
      documents: []
    },
    {
      model_code: "schneider-pm5560",
      vendor_id: "schneider",
      vendor_name: "Schneider Electric",
      category_id: "meter",
      category_name: "电表",
      model_no: "PM5560",
      name: "PowerLogic PM5560",
      desc: "PowerLogic 电能质量分析表。",
      status: "active",
      updated_at: "2026-09-14 11:20",
      identifiers: [{ scheme: "vendor_model", issuer: "schneider", value: "PM5560" }],
      aliases: ["PowerLogic PM5560"],
      oem_equivalents: [],
      tags: [{ name: "ua", semantic: "meter.voltage_a", data_type: "f32", unit: "V", rw: "r", addr: "holding:{base}:f32", props: "history / 0.1" }],
      versions: [
        { revision: 1, label: "2026 年款", status: "published", hardware_rev: "A", firmware_range: ">=2.0", published_at: "2026-09-14 11:20", updated_at: "2026-09-14 11:20", hash: "sha256:ab12cd34ef5678901234567890abcdef1234567890abcdef1234567890abcdef", tags: 1, params: 1 }
      ],
      business_profiles: [],
      documents: []
    },
    {
      model_code: "acme-gw200",
      vendor_id: "acme",
      vendor_name: "ACME Electric",
      category_id: "gateway",
      category_name: "网关",
      model_no: "GW200",
      name: "边缘协议网关",
      desc: "Modbus / OPC UA 转 MQTT 边缘网关。",
      status: "active",
      updated_at: "2026-12-10 15:40",
      identifiers: [{ scheme: "vendor_model", issuer: "acme", value: "GW200" }],
      aliases: ["ACME GW200"],
      oem_equivalents: [],
      tags: [{ name: "uptime", semantic: "gateway.uptime", data_type: "u32", unit: "s", rw: "r", addr: "holding:0:u32", props: "history" }],
      versions: [
        { revision: 2, label: "2026 年款", status: "published", hardware_rev: "B", firmware_range: ">=1.4", published_at: "2026-12-10 15:40", updated_at: "2026-12-10 15:40", hash: "sha256:0f1e2d3c4b5a69788796a5b4c3d2e1f00112233445566778899aabbccddeeff", tags: 1, params: 0 }
      ],
      business_profiles: [],
      documents: []
    },
    {
      model_code: "abl-em4",
      vendor_id: "abl",
      vendor_name: "ABL",
      category_id: "meter",
      category_name: "电表",
      model_no: "EM4",
      name: "EM4 导轨式电表",
      desc: "单相导轨式电能表。",
      status: "deprecated",
      updated_at: "2026-06-01 08:00",
      identifiers: [{ scheme: "vendor_model", issuer: "abl", value: "EM4" }],
      aliases: ["ABL EM4"],
      oem_equivalents: [],
      tags: [{ name: "kwh", semantic: "meter.energy_import", data_type: "f64", unit: "kWh", rw: "r", addr: "holding:0:u32", props: "history / 0.1" }],
      versions: [
        { revision: 1, label: "2025 年款", status: "retired", hardware_rev: "A", firmware_range: ">=1.0", published_at: "2025-06-01 08:00", updated_at: "2026-06-01 08:00", hash: "sha256:11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff", tags: 1, params: 0 }
      ],
      business_profiles: [],
      documents: []
    }
  ],
  projections: [
    { name: "rs-iot-edge", version: 3, output_schema: 1, status: "published", updated_at: "2026-12-23 10:40", rules: "tags=all; tag_fields=name,semantic,data_type,unit,rw,addr_template,props,desc; extensions=x_*; comm_profiles=all; embed_profiles=false; embed_docs=false" },
    { name: "hmi-display", version: 1, output_schema: 1, status: "draft", updated_at: "2026-12-22 17:10", rules: "tags=all; tag_fields=name,unit,data_type; extensions=[]; comm_profiles=all" },
    { name: "billing", version: 2, output_schema: 1, status: "published", updated_at: "2026-12-20 09:00", rules: "tags=tag:ua,tag:energy_import; tag_fields=name,semantic,unit; business_profile=billing" }
  ],
  users: [
    { user_id: "bootstrap", display_name: "Bootstrap Admin", role: "admin", disabled: false, created_at: "2026-12-23" },
    { user_id: "zhang.wei", display_name: "张伟", role: "editor", disabled: false, created_at: "2026-12-23" },
    { user_id: "dashboard", display_name: "看板只读账号", role: "viewer", disabled: false, created_at: "2026-12-23" },
    { user_id: "li.na", display_name: "李娜（已停用）", role: "viewer", disabled: true, created_at: "2026-12-20" }
  ],
  documents: [
    { doc_id: "doc-dtz341-manual", doc_type: "manual", owner: "model:acme-dtz341", title: "DTZ341 用户手册", lang: "zh-CN", uri: "https://docs.example.com/dtz341-manual.pdf", checksum: "sha256:6b3f…" },
    { doc_id: "doc-dtz341-wiring", doc_type: "wiring", owner: "model:acme-dtz341", title: "DTZ341 接线图", lang: "zh-CN", uri: "https://docs.example.com/dtz341-wiring.pdf", checksum: "sha256:a1c9…" },
    { doc_id: "doc-acme-vendor", doc_type: "certificate", owner: "vendor:acme", title: "ACME 质量体系认证", lang: "zh-CN", uri: "https://docs.example.com/acme-iso9001.pdf", checksum: "sha256:0d4e…" }
  ],
  audit: [
    { ts: "2026-12-23 10:40", actor: "bootstrap", action: "projection.publish", entity: "projection:rs-iot-edge@3", detail: "content_hash=sha256:…" },
    { ts: "2026-12-23 10:32", actor: "zhang.wei", action: "version.publish", entity: "model_version:acme-dtz341@3", detail: "content_hash=sha256:3440efb7…" },
    { ts: "2026-12-23 09:12", actor: "zhang.wei", action: "version.update", entity: "model_version:acme-dtz341@4", detail: "edit_version=2" },
    { ts: "2026-12-23 08:55", actor: "bootstrap", action: "user.create", entity: "user:zhang.wei", detail: "role=editor" },
    { ts: "2026-12-22 17:40", actor: "zhang.wei", action: "document.create", entity: "document:doc-dtz341-wiring", detail: "owner=model:acme-dtz341" },
    { ts: "2026-12-22 16:02", actor: "bootstrap", action: "user.token.rotate", entity: "user:dashboard", detail: "" }
  ],
  health: {
    api: "ok",
    db: "ready",
    sync: "rs-iot-edge@3",
    metrics: "ok"
  }
};
