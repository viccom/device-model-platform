import { safeExternalUrl } from './url'

/**
 * 生成到 iot-script-hub 的「适用脚本」检索深链。
 *
 * 基址来自 `GET /api/v1/meta` 的 `integrations.hub_base_url`（运维配置，非用户输入）：
 * 未配置或不是 http(s) 时返回 null，调用方必须隐藏入口，不能渲染空链接。
 *
 * Hub 侧消费形态：`/?applicability_type=model&applicability_id={model_code}`。
 * `applicability` 的 id 是跨仓不透明字符串（见跨仓集成 ADR），此处只做 URL 编码，
 * 不校验它在 Hub 是否真的存在——两库之间不建外键、不做实时调用。
 */
export function hubScriptSearchUrl(baseUrl: string | null | undefined, modelCode: string): string | null {
  const safeBase = safeExternalUrl(baseUrl)
  const code = modelCode.trim()
  if (!safeBase || !code) return null
  const url = new URL(safeBase)
  const path = url.pathname.replace(/\/+$/, '')
  url.pathname = `${path}/`
  url.search = ''
  url.hash = ''
  url.searchParams.set('applicability_type', 'model')
  url.searchParams.set('applicability_id', code)
  return url.toString()
}
