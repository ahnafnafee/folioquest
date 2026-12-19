import { create } from "@opentunnel/client"
import { randomBytes } from "node:crypto"
import { pathToFileURL } from "node:url"

export async function openRoute(port, signal, factory = create) {
  if (!Number.isInteger(port) || port < 1024 || port > 65535) throw Error("Local port required")
  const route = "fq-" + randomBytes(12).toString("hex")
  const client = factory({ api: "https://opentunnel.xyz" })
  const connection = await client.tunnel.connect({
    profile: "folioquest", routes: { [route]: "127.0.0.1:" + port },
    onRouteConflict: "fail", signal,
  })
  const url = connection.urls[route]
  if (typeof url !== "string" || !url.startsWith("https://" + route + ".") ||
      !/^https:\/\/[a-z0-9-]+\.[a-z0-9-]+\.opentunnel\.xyz$/.test(url)) {
    await connection.close()
    throw Error("Unexpected tunnel URL")
  }
  return { url, connection }
}

async function main() {
  const controller = new AbortController()
  process.stdin.once("end", () => controller.abort())
  process.stdin.once("error", () => controller.abort())
  process.stdin.resume()
  const { url, connection } = await openRoute(Number(process.argv[2]), controller.signal)
  process.stdout.write(url + "\n")
  try { await connection.closed } finally { await connection.close() }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().then(() => process.exit(0), () => process.exit(1))
}
