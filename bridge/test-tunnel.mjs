import assert from "node:assert/strict"
import { openRoute } from "./opentunnel.mjs"
let closes = 0
function mock(bad=false) {
  return ({api}) => ({tunnel:{connect:async options=>{
    assert.equal(api, "https://opentunnel.xyz")
    assert.equal(options.profile, "folioquest")
    const [[route,target]]=Object.entries(options.routes)
    assert.equal(target,"127.0.0.1:47837")
    assert.match(route,/^fq-[a-f0-9]{24}$/)
    return {urls:{[route]:"https://"+route+".demo.opentunnel.xyz"+(bad?".invalid":"")}, close:async()=>{closes++}}
  }}})
}
const a=await openRoute(47837,undefined,mock())
const b=await openRoute(47837,undefined,mock())
assert.notEqual(a.url,b.url)
await a.connection.close()
await b.connection.close()
await assert.rejects(openRoute(47837,undefined,mock(true)))
assert.equal(closes,3)
console.log("Mock routes and URL validation passed.")
