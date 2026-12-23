export interface PageResult<T> {
  items: T[]
  limit: number
  offset: number
}

/**
 * 后端列表不返回 total；当请求页恰好越界（总数是 limit 的整数倍）时，
 * 回退到上一页，避免用户看到空页。
 */
export async function fetchPageWithBackoff<T>(
  fetchPage: (offset: number) => Promise<PageResult<T>>,
  offset: number,
  limit: number,
): Promise<PageResult<T>> {
  const page = await fetchPage(offset)
  if (page.items.length === 0 && offset > 0) {
    return fetchPage(Math.max(0, offset - limit))
  }
  return page
}
