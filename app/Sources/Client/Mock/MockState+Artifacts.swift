import Foundation

extension MockState {
    /// A Gallery folder's items: an artifact is listed from its own record, with its chat's title.
    func galleryItems(kind: GalleryKind, tag: String?) -> [GalleryItem] {
        guard kind == .artifact else { return gallery.values.filter { $0.kind == kind } }
        return artifacts.values.map(\.artifact)
            .filter { artifact in tag.map(artifact.tags.contains) ?? true }
            .map { artifact in
                GalleryItem(
                    id: artifact.id, kind: .artifact, path: artifact.path, chatId: artifact.chatId,
                    createdAt: artifact.createdAt, chatTitle: artifact.chatId.flatMap { chats[$0]?.title },
                    title: artifact.title, tags: artifact.tags)
            }
    }

    /// Replaces an artifact's page as Rust would: refused when it changed since `basedOn`, the old page kept.
    mutating func changeArtifact(id: String, basedOn: Int, content: (MockState) -> String?) throws -> Artifact {
        guard var page = artifacts[id], let content = content(self) else {
            throw ClientError(code: .notFound, detail: "artifact not found")
        }
        guard page.artifact.version == basedOn else {
            throw ClientError(code: .artifactChanged, detail: "now version \(page.artifact.version)")
        }
        artifactPages[id, default: [:]][basedOn] = page.content
        page.versions.insert(ArtifactVersion(version: basedOn, createdAt: Date()), at: 0)
        page.content = content
        page.shown = Self.framePage(content)
        page.artifact.version += 1
        artifacts[id] = page
        return page.artifact
    }

    /// Sample artifacts in one chat, for its reply's cards, the pane's switcher, its versions and the Gallery's tags.
    mutating func addDemoArtifacts(chatId: String, now: Date) {
        let samples: [(title: String, tags: [String], body: String)] = [
            ("How a pendulum swings", ["physics"], Self.pendulumPage),
            ("Launch timeline", ["work", "launch"], Self.timelinePage),
            ("Compound interest", ["money"], Self.interestPage),
        ]
        for (index, sample) in samples.enumerated() {
            let id = "artifact-\(index)"
            let made = now.addingTimeInterval(Double(index - samples.count) * 3600)
            let body = "<h1>\(sample.title)</h1>\n\(sample.body)"
            artifacts[id] = ArtifactDetail(
                artifact: Artifact(
                    id: id, path: "assets/\(id).html", chatId: chatId, title: sample.title, tags: sample.tags,
                    createdAt: made),
                content: body, shown: Self.framePage(body))
        }
    }

    /// The reply's step that made a sample artifact, as a saved chat carries it: its card follows the step.
    func demoArtifactCall(_ id: String) -> ChatPart? {
        guard let artifact = artifacts[id]?.artifact else { return nil }
        let media = ToolResultMeta.Media(
            kind: .artifact, path: artifact.path, mediaType: "text/html", alt: artifact.title)
        return .tool(
            ToolCall(
                id: "call-\(id)", name: "roci_artifact",
                activity: .init(key: "roci_artifact.create", subject: artifact.title), state: .done,
                output: .init(content: "", meta: ToolResultMeta(toolName: "roci_artifact", media: [media]))))
    }

    /// A body in a page, as Rust frames one. The mock has no bundled stylesheet, so its frame carries the few
    /// rules the samples use, under the stylesheet's own names.
    private static func framePage(_ body: String) -> String {
        """
        <!doctype html>
        <html>
        <head>
        <meta charset="utf-8">
        <style>
          :root { color-scheme: light dark; --page: light-dark(#ffffff, #161616); --raised: light-dark(#fafafa, #242424);
            --text: light-dark(#1d1d1f, #f2f2f2); --muted: light-dark(#5c5c5c, #aeaeae);
            --axis: light-dark(#8a8a8a, #7a7a7a); --line: light-dark(rgb(0 0 0 / 0.14), rgb(255 255 255 / 0.16));
            --accent: light-dark(#b4532a, #e39b4a); accent-color: var(--accent); }
          body { margin: 0; padding: 20px; font: 13px/1.5 -apple-system, system-ui, sans-serif; color: var(--text);
            background: var(--page); }
          h1 { font-size: 22px; line-height: 1.25; margin: 0 0 6px; } p { margin: 0 0 12px; }
          label { display: block; color: var(--muted); font-size: 12px; }
          article { background: var(--raised); border: 1px solid var(--line); border-radius: 8px; padding: 12px;
            margin: 0 0 12px; }
          .row { display: flex; gap: 12px; margin: 0 0 12px; } .row > article { flex: 1; margin: 0; }
          .stat > strong { display: block; font-size: 20px; }
          input[type=range] { width: 100%; } svg, canvas { width: 100%; height: auto; display: block; }
        </style>
        </head>
        <body>
        \(body)
        </body>
        </html>
        """
    }

    private static let interestPage = """
        <p>Growth on growth: move a slider and watch the curve bend.</p>
        <article>
          <svg viewBox="0 0 600 240"><path id="flat" fill="none" stroke="var(--axis)" stroke-width="2"/>
            <path id="curve" fill="none" stroke="var(--accent)" stroke-width="3"/></svg>
        </article>
        <div class="row">
          <article class="stat"><label>After <span id="y"></span> years</label><strong id="total"></strong></article>
          <article class="stat"><label>Of which interest</label><strong id="gain"></strong></article>
        </div>
        <label>Rate: <span id="r"></span>% a year</label><input id="rate" type="range" min="1" max="15" value="7">
        <label>Years</label><input id="years" type="range" min="5" max="40" value="25">
        <script>
          const start = 10000, get = id => document.getElementById(id), money = n => "$" + Math.round(n).toLocaleString();
          function draw() {
            const rate = +get("rate").value / 100, years = +get("years").value, end = start * (1 + rate) ** years;
            const at = (t, v) => (t / years * 600) + "," + (230 - v / end * 220);
            const line = grow => Array.from({ length: years + 1 }, (_, t) => at(t, grow(t))).join(" L");
            get("curve").setAttribute("d", "M" + line(t => start * (1 + rate) ** t));
            get("flat").setAttribute("d", "M" + line(t => start * (1 + rate * t)));
            get("total").textContent = money(end); get("gain").textContent = money(end - start);
            get("r").textContent = get("rate").value; get("y").textContent = years;
          }
          get("rate").oninput = get("years").oninput = draw; draw();
        </script>
        """

    private static let pendulumPage = """
        <p>Its period depends on its length, not its weight.</p>
        <article><canvas id="c" width="600" height="300"></canvas></article>
        <label>Length: <span id="l"></span> m, one swing every <span id="t"></span> s</label>
        <input id="len" type="range" min="0.3" max="2.5" step="0.1" value="1">
        <script>
          const c = document.getElementById("c"), g = c.getContext("2d"), len = document.getElementById("len");
          const dark = matchMedia("(prefers-color-scheme: dark)");
          function frame(ms) {
            const l = +len.value, period = 2 * Math.PI * Math.sqrt(l / 9.81);
            const a = 0.5 * Math.cos(ms / 1000 * 2 * Math.PI / period), r = l * 100;
            const x = 300 + r * Math.sin(a), y = 20 + r * Math.cos(a);
            g.clearRect(0, 0, 600, 300); g.lineWidth = 2;
            g.strokeStyle = getComputedStyle(document.body).color; g.fillStyle = dark.matches ? "#e39b4a" : "#b4532a";
            g.beginPath(); g.moveTo(300, 20); g.lineTo(x, y); g.stroke();
            g.beginPath(); g.arc(x, y, 14, 0, 7); g.fill();
            document.getElementById("l").textContent = l.toFixed(1);
            document.getElementById("t").textContent = period.toFixed(2);
            requestAnimationFrame(frame);
          }
          requestAnimationFrame(frame);
        </script>
        """

    private static let timelinePage = """
        <p>Docs, beta, then launch day.</p>
        <article class="stat"><label>This week</label><strong>Finish the docs</strong></article>
        <article class="stat"><label>Friday</label><strong>Beta ships</strong></article>
        <article class="stat"><label>In two weeks</label><strong>Launch day</strong></article>
        """
}
