// Takes reports from VOID (`launcher/src-tauri/src/reports.rs`) and files each in a private GitHub repository. See README.md.
// It keeps nothing itself, and nothing of who sent a report (no address, no place) goes into the repository.
//
// A report is a session's whole log in a zip file, and the free plan gives a request ten milliseconds of work. So VOID sends it in base64, the way GitHub
// wants it, and says the rest in the address; here the bytes are only put between the start and the end of what GitHub is sent, and never read as a text.
const ENGINES = ['native', 'classic'], KINDS = ['ok', 'crash', 'nostart', 'sent']
const MOST = 15_000_000

// How a zip file begins, in base64. (The first builds with reports sent the text as it is.)
const ZIP = 'UEsD'

const say = (status, text) => new Response(text, { status, headers: { 'content-type': 'text/plain' } })

export default {
  async fetch(request, env) {
    if (request.method !== 'POST') return say(405, 'VOID reports')
    if (Number(request.headers.get('content-length') ?? 0) > MOST) return say(413, 'Too long')
    // (Only for counting; it is not kept.)
    const from = request.headers.get('cf-connecting-ip') ?? 'unknown'
    if (env.LIMIT && !(await env.LIMIT.limit({ key: from })).success) return say(429, 'Too many')
    const [version, engine, kind] = ['version', 'engine', 'kind'].map(name => new URL(request.url).searchParams.get(name) ?? '')
    if (!/^\d{1,3}(\.\d{1,3}){2}$/.test(version) || !ENGINES.includes(engine) || !KINDS.includes(kind)) return say(400, 'Not a report')
    const content = new Uint8Array(await request.arrayBuffer())
    if (content.length > MOST) return say(413, 'Too long')
    // (Without a quote or a backslash in it, it can't be more than the one text it stands in. Whether it is base64 GitHub looks at.)
    if (!content.length || content.includes(0x22) || content.includes(0x5c)) return say(400, 'Not a report')

    const now = new Date().toISOString()
    const name = `${now.slice(0, 10)}_${now.slice(11, 19).replaceAll(':', '-')}_${crypto.randomUUID().slice(0, 8)}`
    const zip = content.length > 4 && String.fromCharCode(...content.subarray(0, 4)) === ZIP
    const path = `${version}/${engine}/${kind}/${name}.${zip ? 'zip' : 'txt'}`
    const [start, end] = [`{"message":"${version} ${engine} ${kind}","content":"`, '"}'].map(text => new TextEncoder().encode(text))
    const body = new Uint8Array(start.length + content.length + end.length)
    body.set(start)
    body.set(content, start.length)
    body.set(end, start.length + content.length)
    // GitHub refuses a write while another one is under way.
    for (let i = 0; i < 5; i++) {
      const answer = await fetch(`https://api.github.com/repos/${env.REPOSITORY}/contents/${path}`, {
        method: 'PUT', body,
        headers: { authorization: `Bearer ${env.GITHUB_TOKEN}`, accept: 'application/vnd.github+json', 'content-type': 'application/json', 'user-agent': 'void-reports' },
      })
      if (answer.ok) return say(201, 'Filed')
      if (answer.status !== 409) { console.error('GitHub', answer.status, (await answer.text()).slice(0, 300)); break }
      await new Promise(done => setTimeout(done, 300 * (i + 1) + Math.random() * 300))
    }
    return say(502, 'Not filed')
  },
}
