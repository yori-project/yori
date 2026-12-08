# Program icons: sources

Every program in the agent catalog (`crates/app/catalog/catalog.toml`)
has a row here (client.md, "Program icons and the agent
catalog"). By the owner's decision of 2026-11-10 (D24 as
changed), every program shows its **official mark**: its owner's own
published mark, taken only from that owner's site or repository, never
redrawn and never from a third-party icon site, and converted
mechanically only where it breaks the bounds below (a style sheet's
rules written as the presentation attributes they set, an editor's
bookkeeping attributes dropped: the same shapes and colours). Its row
gives where the file came from, the SHA-256 of the file as downloaded
(and of the file shipped, where it was converted), the date, and the
owner's brand terms as they were checked, so it's on record that they
weren't met; the decision ships it regardless. The file sits in this
folder, named by the entry's `icon`. Where an owner publishes no file
the app can draw (none at all, only pictures, one that needs a filter
or mask to look right, or one with nothing solid at 12 px), the program shows **our own mark**: its letters
on a rounded square, in the colours its catalog entry gives, drawn by
Yori, until the owner of Yori
supplies one; its row says why.

A mark's file is an SVG of at most 64 KiB or a PNG of at most 256 KiB
and 2048 × 2048 pixels (`model/icon.rs`). An SVG may hold paths and the
basic shapes (`rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`) in
groups, with gradients, clip paths, bounded masks (at most 8 masked
elements, never nested), bounded filters (at most 16 filtered elements, at
most 16 primitives per filter and 64 in all, safe primitives only, blur
`stdDeviation` at most 64, internal `url(#id)` references only), a title
and a description; `<metadata>` is skipped with everything in it, unless
something in it is an element resvg knows. No text, images, scripts,
styles (a `<style>` in any namespace, `style` or `class`), dashed
strokes, or references outside itself; a bare `<!DOCTYPE …>` line is
fine, a DTD that declares anything isn't. At most 16 elements are
clipped, and no clip path is clipped itself. What it draws stays within
8 times its own size of it, it draws something, its elements nest at
most 32 deep, and its paths have at most 64 moves, arcs or closings in a
row. A PNG is decoded with bounded memory and area-averaged in
premultiplied alpha into the target box, keeping its shape. One outside
those bounds isn't drawn: its program keeps our own mark.

Every entry's terms were checked on 2026-11-10, by
an agent with web access reading the program owner's own pages and
repositories, never a third-party icon site. Each row below gives the
verdict and the clause it turns on; its check, further down, gives the
pages, the clauses quoted word for word, what they say about (a) showing
the mark to name the program in another program's interface at 12–16 px,
(b) scaling it and (c) the pane bar's dulling, and whether an official
SVG is published and within the bounds above (tested with
`model::icon`'s own check). The
agent's reading is not legal advice: the owner's merge is the decision. A
verdict is **allowed** (the terms clearly permit naming use and scaling, and
dulling or say nothing of it), **not allowed** (they forbid it or ask for
permission we don't have) or **unclear** (silent, ambiguous or unreadable).
A repository's code licence is never permission for a trademark. None of the
fourteen is allowed; the marks below ship by the owner's decision, not by
their terms.

The marks were taken on 2026-11-10, each downloaded into a
scratch folder, checked against the bounds there with `model::icon`'s
own check, rasterised at 12 and 16 px, and only then copied here. Where
an owner publishes light and dark versions of a single-colour mark, the
one for dark backgrounds is shipped, for Yori Dark, the default theme.

| Catalog id | Program | Shipped | Official mark: source, hash, date; terms as checked |
|---|---|---|---|
| `claude-code` | Claude Code | official mark | `claude-code.svg`: <https://claude.com/icon.svg> (Anthropic's own site; the symbol of Claude Code's own docs logo, <https://code.claude.com/docs/en/overview>), SHA-256 `b150888bc7257af83e3b85d3c2be4294f88986026f8168f6c12fc1fde6697350` as downloaded, not converted, 2026-11-10. Terms **not allowed**, 2026-11-10: Anthropic's [trademark guidelines](https://www.anthropic.com/legal/trademark-guidelines) say "You may only use our trademarks as specifically permitted by us and only in materials we approve beforehand", and allow no change of colour. Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#claude-code) |
| `codex` | Codex | official mark | `codex.png`: the Codex app icon from <https://openai.com/codex/> (<https://images.ctfassets.net/kftzwdyauwt9/77tJ5U1tgxHMZflZ5m4Z24/ace4d8b6ad200d87ebcb69c466344343/Blossom_4k_Icon_1.png>, 250 × 250 RGBA PNG), SHA-256 `1c8f9becc540f8aaf7047a30b7d5e2c1c47090e24b6ee73e859dd690a0cd802b` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-10: OpenAI's [brand page](https://openai.com/brand/) refused every fetch (HTTP 403) when the terms were checked. Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#codex) |
| `gemini-cli` | Gemini CLI | official mark | `gemini-cli.png`: its repository's official icon, <https://raw.githubusercontent.com/google-gemini/gemini-cli/776d6b6ea0f1216ee441a56f91792c599b75408e/packages/vscode-ide-companion/assets/icon.png> (1645 × 1645 PNG), SHA-256 `351e9f5b1bf863d738cd7be4ed040a625a1419450ae7fc490143e4042b7c2438` as downloaded, not converted, 2026-11-21. Terms **not allowed**, 2026-11-10: Google's [brand terms](https://partnermarketinghub.withgoogle.com/brands/google/trademarks-and-terms/terms-and-conditions/) license its logos only "provided that Google expressly approves your permission request". Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#gemini-cli) |
| `antigravity` | Antigravity | official mark | `antigravity.png`: <https://antigravity.google/assets/image/antigravity-logo.png> (276 × 276 RGBA PNG), SHA-256 `193ba1805de11c23cd0c7a1df92aa0a886708e57350f6f7766100afe5befed73` as downloaded, not converted, 2026-11-21. Terms **not allowed**, 2026-11-21: Google's [brand terms](https://partnermarketinghub.withgoogle.com/brands/google/trademarks-and-terms/terms-and-conditions/) license its logos only "provided that Google expressly approves your permission request". Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#antigravity) |
| `opencode` | OpenCode | official mark | `opencode.svg`: <https://opencode.ai/brand/files/opencode-logo-transparent-dark.svg> (the logo for dark backgrounds), SHA-256 `502ff18efbef0432d8a702481669767c0738d744d18c45d6c3bd3b776d2d6a8e` as downloaded, not converted, 2026-11-10. Terms **not allowed** at our sizes, 2026-11-10: the [brand guidelines](https://opencode.ai/brand) set the logo's minimum at "At least 16 × 20px", more than a 12 or 16 px box holds of a 4:5 logo, and say "Do not recolor the logo in new colors." Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#opencode) |
| `aider` | Aider | official mark | `aider.svg`: its repository's pinned-tab icon, <https://raw.githubusercontent.com/Aider-AI/aider/5dc9490bb35f9729ef2c95d00a19ccd30c26339c/aider/website/assets/icons/safari-pinned-tab.svg> (its favicon's pixel "a" cut from a black square; its logo, `logo.svg`, sets its letters as `<text>`, which can't be converted mechanically), SHA-256 `145269573c298162e3e032de7563d39e6db234d29fbb7a7312f251e28cc374a6` as downloaded, not converted, 2026-11-10. Terms **unclear**, 2026-11-10: no brand or trademark terms found on [aider.chat](https://aider.chat/) or in its repository (Apache-2.0, which isn't trademark permission). Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#aider) |
| `copilot-cli` | Copilot CLI | official mark | `copilot-cli.svg`: GitHub's Copilot icon at 16 px from GitHub's own icon repository, <https://raw.githubusercontent.com/primer/octicons/68ec2de8d0ddfcbb7497da01d0b7d98eb5593020/icons/copilot-16.svg> (it sets no colour, so it draws black), SHA-256 `b5bfc7d50d1ec20a03e696f27fae38faa5376dcce0d6f2c49f25b3462d2a8e9b` as downloaded, not converted, 2026-11-10. Terms **not allowed**, 2026-11-10: GitHub's [logo guidelines](https://brand.github.com/foundations/logo) say "Do not use GitHub trademarks, logos, or artwork without GitHub’s prior written permission", and Copilot "no longer has a standalone logo". Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#copilot-cli) |
| `amp` | Amp | official mark | `amp.svg`: the press kit's app icon, <https://ampcode.com/app-icon.svg> (within the bounds `model::icon` sets for `<filter>`s), SHA-256 `40c79d8c7baa04c2fee214cc1c66a9797eb6aa96bec6c5b20c7d12cd66490696` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-10: the [press kit](https://ampcode.com/press-kit) publishes logos with no terms of use. Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#amp) |
| `cursor-cli` | Cursor CLI | official mark | `cursor-cli.svg`: the 2.5D cube from the [brand page](https://cursor.com/brand)'s assets, <https://ptht05hbb1ssoooe.public.blob.vercel-storage.com/assets/brand/cursor-brand-assets.zip>, `General Logos/Cube/SVG/CUBE_25D.svg`, SHA-256 `b988bb319a68358fd4ba751ab3813e82c8bb04e6c2f2ed913889a9b621471b14` as downloaded, 2026-11-10; **converted**: its `<style>` sheet's five `.stN { fill: … }` rules written as each path's `fill` attribute, the sheet and the `<defs>` it emptied removed, nothing else changed (shipped SHA-256 `af0cbc25ca2a5242690749de87453bf9963d0120d7522fd2247d7030f83a5931`). Terms **unclear**, 2026-11-10: the brand page publishes assets with no terms of use. Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#cursor-cli) |
| `goose` | Goose | official mark | `goose.svg`: its desktop app's icon (the goose on a white rounded square), <https://raw.githubusercontent.com/aaif-goose/goose/72b8db883ff827f5aa0a0955e2007d1407f5d9b9/ui/desktop/src/images/icon.svg>, SHA-256 `b4a9ab0aa1da378732f41c0e00733e7a37c9b97bab368ea6fddc25821ddbefc2` as downloaded, not converted, 2026-11-10. Terms **unclear**, 2026-11-10: no brand terms for goose found on [goose-docs.ai](https://goose-docs.ai/), its foundation's site or its repository, which asks only that distributions "Not use "Goose" trademarks in ways that imply official endorsement". Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#goose) |
| `qwen-code` | Qwen Code | official mark | `qwen-code.svg`: <https://raw.githubusercontent.com/QwenLM/qwen-code/138185d78103624a34de716b26058a4b834986ed/packages/desktop/bootstrap/qwen-code-logo.svg>, SHA-256 `24156c849c9124505e13b38c6583a9d5d85a1f57d996c324d967f480a4d88696` as downloaded, not converted, 2026-11-10. Terms **unclear**, 2026-11-10: no brand terms found; [Qwen's terms of service](https://qwen.ai/termsservice) render only by script and couldn't be read. Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#qwen-code) |
| `crush` | Crush | official mark | `crush.svg`: the heart from Crush's logo (the logo itself is a PNG), as its repository publishes it, <https://raw.githubusercontent.com/charmbracelet/crush/1b37350c8afb8d905cfa67a941ba495d554d4141/internal/cmd/stats/heartbit.svg>, SHA-256 `18dbd031c970bd501f8e420896f4bf34b27bd2c460352286384f33cb61aad21f` as downloaded, 2026-11-10; **converted**: its `<style>` sheet's three `.cls-N { fill: … }` rules written as the `fill` attribute of each shape that had the class, the sheet and the `<defs>` it emptied removed, and the drawing program's `data-name` attributes dropped, nothing else changed (shipped SHA-256 `0641eff2ae3392184e2753eaf3b80181be8fa4370d0f8cc293e82e8d5c72e4fb`). Terms **unclear**, 2026-11-10: no brand page on [charm.land](https://charm.land/) (`/brand` is a 404); its licence says it gives "no right under these Terms and Conditions to use our trademarks". Shipped by the owner's decision, D24 as changed 2026-11-10. [Check](#crush) |
| `droid` | Droid | official mark | `droid.svg`: Factory's official icon from its repository, <https://raw.githubusercontent.com/Factory-AI/factory/60bc889597017e07d918ad67269b10274cde4b99/docs/favicon.svg>, SHA-256 `4a6e2ad6af6635472cbf4a4e5e25046b2453793bf2be8a9b9f29c3cb88adc0cf` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-10: no brand, press or trademark page on [factory.com](https://factory.com/) (factory.ai's new address). Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#droid) |
| `vscode` | VS Code | official mark | `vscode.png`: `vscode.png` (1024 × 1024 RGBA PNG) from the [brand page](https://code.visualstudio.com/brand)'s official icon pack, <https://code.visualstudio.com/assets/branding/visual-studio-code-icons.zip>, SHA-256 `7ac29e00cd66e549acc2ea6a99a813f92cb23a6d165293be6959845670f0c5a4` as unpacked, not converted, 2026-11-21. Terms **not allowed**, 2026-11-10: Microsoft's [trademark guidelines](https://www.microsoft.com/en-us/legal/intellectualproperty/trademarks) say "our logos, app and product icons, illustrations, photographs, videos, and designs can never be used without an express license", and the VS Code brand page's allowed uses don't include ours. Shipped by the owner's decision, D24 as changed 2026-11-21. [Check](#vscode) |
| `node` | Node.js | official mark | `node.svg`: <https://raw.githubusercontent.com/nodejs/nodejs.org/main/apps/site/public/static/logos/nodejsHex.svg> (Node.js's official website repository, solid hexagon mark), SHA-256 `e4c8de546b2462ad9497679c55609701144ffacd8e18ac17a7f7f7b795de9fe7` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-21: [OpenJS Foundation Trademark Policy](https://openjsf.org/trademark-policy) restricts logo alterations (dulling). Shipped by the owner's decision, D24. |
| `typescript` | TypeScript | official mark | `typescript.svg`: <https://raw.githubusercontent.com/microsoft/TypeScript-Website/v2/packages/typescriptlang-org/static/branding/ts-logo-256.svg> (Microsoft's official TypeScript website repository), SHA-256 `57dfde8fe68a5c12c4e13fe966a98fa20ead2698c097a0e52b1539d10053ecef` as downloaded, not converted, 2026-11-21. Terms **not allowed**, 2026-11-21: Microsoft's [trademark guidelines](https://www.microsoft.com/en-us/legal/intellectualproperty/trademarks) require an express license for logos and product icons. Shipped by the owner's decision, D24. |
| `bun` | Bun | official mark | `bun.svg`: <https://bun.sh/logo.svg> (Bun's own site / press kit), SHA-256 `6395a2d7c1700c4397d0f0bf0ad466b6d01787dc22ad0a17cb0e1d45c31463a8` as downloaded, 2026-11-21; **converted**: inline `style` attributes written as SVG presentation attributes and `data-name` bookkeeping attributes dropped (shipped SHA-256 `1085f6fdff2c02c1d1be28828ed62329b06afa0b9c44ce80e13629b75467e9b7`). Terms **unclear**, 2026-11-21: Bun's [press kit](https://bun.sh/docs/project/press-kit) publishes logo assets without separate terms for in-app naming. Shipped by the owner's decision, D24. |
| `deno` | Deno | official mark | `deno.svg`: <https://deno.com/logo.svg> (Deno's own site, white mark for dark backgrounds), SHA-256 `a5cfe0f55496ac3ccb2ad8413757304371316f14344324507ea2aee5533b2a37` as downloaded, 2026-11-21; **converted**: inline `style` attributes written as SVG presentation attributes and Serif editor namespace attributes dropped (shipped SHA-256 `3eef78d9ff753dec20049f620973bbd6693638356881cffe4062fdd3dddb0332`). Terms **unclear**, 2026-11-21: [Deno branding](https://deno.com/branding) publishes assets without explicit dulling permission. Shipped by the owner's decision, D24. |
| `npm` | npm | official mark | `npm.svg`: <https://raw.githubusercontent.com/npm/logos/master/npm%20square/n.svg> (npm's official logos repository), SHA-256 `2f39719d596d7141fccd4f66ad61b0396e9b358bddaba78fa4747ce559e458cf` as downloaded, 2026-11-21; **converted**: `<style>` `.cls-1`/`.cls-2` rules written as path `fill` attributes and empty `<defs>` removed (shipped SHA-256 `c102dd43f8e204323fb4e5adf19ac5469659a1709c2344b76e7a893a1cecc021`). Terms **not allowed**, 2026-11-21: [npm Logos and Usage Policy](https://docs.npmjs.com/policies/logos) forbids altering brand colours (dulling). Shipped by the owner's decision, D24. |
| `pnpm` | pnpm | official mark | `pnpm.png`: <https://raw.githubusercontent.com/pnpm/pnpm.io/main/static/img/favicon.png> (32 × 32 RGBA PNG from pnpm's official site repository), SHA-256 `97c0104f190345be07d001af229891c6d1e7884507258191304e0967c4a7a67a` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-21: [pnpm logos](https://pnpm.io/logos) publishes logos without separate trademark usage terms. Shipped by the owner's decision, D24. |
| `yarn` | Yarn | official mark | `yarn.svg`: <https://raw.githubusercontent.com/yarnpkg/assets/master/yarn-kitten-circle.svg> (Yarn's official assets repository), SHA-256 `683406caba9c47fb2ea29e6ffe7fc951da41e6678e40100acb7d62073a7c64a3` as downloaded, 2026-11-21; **converted**: `<style>` `.st0`/`.st1` rules written as path `fill` attributes and `<style>` removed (shipped SHA-256 `be42a5831a2743a2b63aaa00c86015a75368e807415f8e1d5846626fa094097e`). Terms **unclear**, 2026-11-21: no separate trademark terms published in `yarnpkg/assets`. Shipped by the owner's decision, D24. |
| `python` | Python | official mark | `python.png`: <https://www.python.org/static/apple-touch-icon-144x144-precomposed.png> (144 × 144 RGBA PNG from python.org), SHA-256 `bb471012989f8309826369d2d20415aced04fb98336d755a1c53a9123e5e7a6f` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-21: [PSF Trademark Usage Policy](https://www.python.org/psf/trademarks/) allows unaltered naming use but forbids colour alterations (dulling). Shipped by the owner's decision, D24. |
| `rust` | Rust | official mark | `rust.svg`: <https://raw.githubusercontent.com/rust-lang/rust-artwork/main/logo/rust-logo-white-outline.svg> (Rust Foundation's official artwork repository, white mark for dark backgrounds), SHA-256 `c7a5fb03c8c4ddedcf2d2aa99ac607ee30cd266df7fa39b3d355d16efabcfcca` as downloaded, 2026-11-21; **converted**: inline `style` attributes written as SVG presentation attributes (shipped SHA-256 `64d20905a92890b3149d7236806105029f726ec679a6d0007d660565238ee676`). Terms **unclear**, 2026-11-21: [Rust Foundation Logo Policy](https://rustfoundation.org/policy/rust-trademark-policy/) governs trademark use separately from CC-BY artwork. Shipped by the owner's decision, D24. |
| `go` | Go | official mark | `go.png`: <https://go.dev/images/favicon-gopher.png> (288 × 288 RGBA PNG, Go's official Gopher favicon on go.dev), SHA-256 `5b6e0237cea9986bc897212c8368ae46e87137035df179361c3ef6304e5877ec` as downloaded, not converted, 2026-11-21. Terms **allowed** (Go Gopher by Renée French, CC BY 4.0, [go.dev/blog/gopher](https://go.dev/blog/gopher)). Shipped under D24. |
| `ruby` | Ruby | official mark | `ruby.svg`: <https://www.ruby-lang.org/images/header-ruby-logo.svg> (ruby-lang.org's official logo SVG), SHA-256 `128ab0befae77abb5b74f6082b9b9185a0d99558d04c98b1e56de1fa65c28ce6` as downloaded, 2026-11-21; **converted**: `<style>` rules and inline `style` written as presentation attributes, `data-name` dropped (shipped SHA-256 `f58af696515dbd1e960c889b083ec310f63eabef59b8215120fe23e8ac30e74a`). Terms **allowed** (CC BY-SA 2.5, Yukihiro Matsumoto / Ruby Visual Identity Team, [ruby-lang.org/en/about/logo](https://www.ruby-lang.org/en/about/logo/)). Shipped under D24. |
| `docker` | Docker | official mark | `docker.png`: <https://www.docker.com/app/uploads/brand/icon/docker-favicon-270x270.png> (270 × 270 PNG from docker.com's official brand assets), SHA-256 `296970c169426728f08787a32486aef330b5ddce9b863845927b31954394a653` as downloaded, not converted, 2026-11-21. Terms **not allowed**, 2026-11-21: [Docker Brand Guidelines](https://www.docker.com/company/newsroom/media-resources/) prohibit altering logo colours (dulling). Shipped by the owner's decision, D24. |
| `kubernetes` | Kubernetes | official mark | `kubernetes.svg`: <https://raw.githubusercontent.com/kubernetes/kubernetes/master/logo/logo.svg> (Kubernetes's official repository), SHA-256 `a8f6c3b81e588eb0eee4b5ae707ad11b16d0c5ce132719871e559eed0e61e6bf` as downloaded, 2026-11-21; **converted**: inline `style` attributes written as SVG presentation attributes and Inkscape/Sodipodi/RDF bookkeeping elements and attributes dropped (shipped SHA-256 `b8f795558a3e782bba86702a6efbfb0622b752fdeba6e39da7bbc883e739ab7b`). Terms **not allowed**, 2026-11-21: Linux Foundation [trademark usage](https://www.linuxfoundation.org/legal/trademark-usage) forbids colour variations (dulling). Shipped by the owner's decision, D24. |
| `terraform` | Terraform | official mark | `terraform.svg`: <https://raw.githubusercontent.com/hashicorp/design-system/main/packages/flight-icons/svg-original/terraform-color-24.svg> (HashiCorp's official design-system repository), SHA-256 `5d5f29ff8141e63a145fe1fe59553b33aa028736ecde21db55b23e988f7897d9` as downloaded, not converted, 2026-11-21. Terms **not allowed**, 2026-11-21: [HashiCorp Brand Guidelines](https://www.hashicorp.com/brand) prohibit colour alterations (dulling). Shipped by the owner's decision, D24. |
| `git` | Git | official mark | `git.svg`: <https://git-scm.com/images/logos/downloads/Git-Icon-1788C.svg> (git-scm.com's official logo download), SHA-256 `1080a5430edb6278dc03e4b04efc16c8bed5b943408d648ad721a28836814220` as downloaded, not converted, 2026-11-21. Terms **allowed** (CC BY 3.0 by Jason Long, [git-scm.com/downloads/logos](https://git-scm.com/downloads/logos)). Shipped under D24. |
| `neovim` | Neovim | official mark | `neovim.svg`: <https://raw.githubusercontent.com/neovim/neovim.github.io/master/static/logos/neovim-mark.svg> (Neovim's official site repository), SHA-256 `4d63e1b4de99e936dd8b3c94d5a6ce2b1e7892790030e4e2f47f8ccf9d56d27a` as downloaded, 2026-11-21; **converted**: Sketch bookkeeping attributes dropped and `<description>` renamed to `<desc>` (shipped SHA-256 `e9c7fb9dcf855d6964e45f7546fb8f0951becb5020e96e8df20cd626b883dcfa`). Terms **allowed** (CC BY 3.0, Jason Long / Neovim, `neovim/neovim.github.io`). Shipped under D24. |
| `vim` | Vim | official mark | `vim.svg`: <https://www.vim.org/images/vimlogo.svg> (vim.org's official logo page), SHA-256 `396c5c42bde05364ee563f0f97ae3f68b547018894167cedd53639dec90e5df2` as downloaded, 2026-11-21; **converted**: inline `style` attributes written as SVG presentation attributes and Inkscape/Sodipodi/RDF bookkeeping elements and attributes dropped (shipped SHA-256 `0325765ac66c14aa0572f93999a028009c4a07a494a29093f3755344506b9d25`). Terms **unclear**, 2026-11-21: [vim.org/logos.php](https://www.vim.org/logos.php) publishes the logo without explicit trademark terms. Shipped by the owner's decision, D24. |
| `postgres` | PostgreSQL | official mark | `postgres.png`: <https://www.postgresql.org/media/img/about/press/elephant.png> (540 × 557 RGBA PNG from postgresql.org's press assets), SHA-256 `ff92fb5d12a7fa6b23c2eb403d2edf4fbc58ced802021e1f02c3583cb70957be` as downloaded, not converted, 2026-11-21. Terms **unclear**, 2026-11-21: [PostgreSQL Trademark Policy](https://www.postgresql.org/about/policies/trademarks/) allows nominative reference but does not explicitly permit dulling. Shipped by the owner's decision, D24. |

## Our own SVG marks

Files of ours in this folder, which no official mark's row names. Every
other file here is the official mark its catalog entry's `icon` names,
its row in the table above.

| File | What it is | Used by |
|---|---|---|
| `yori.svg` | Yori's own mark: the app's icon (`install/icon.rs`, its `y` outline from the bundled IBM Plex Sans SemiBold, OFL-1.1, D32) with its square as a path and cut to it; ours, no terms to check | no shipped entry; the smoke checks' stand-in agent, to prove the rasteriser |

## The checks

The written check of every entry, 2026-11-10, in catalog order. A
quote is the page's own words, copied from it that day; anything not in
quotation marks is ours. *Within the bounds* means `model::icon`'s check
accepted the file as published and it rasterised at 12 to 32 px, dulled
and not; *refused* gives the first thing the check named, and what else
in the file it would refuse. The files were downloaded into a scratch
folder only, never into this repository; a SHA-256 is given for each
that is within the bounds. These checks are as they were made: the file
each program ships is the one its row in the table above names, which
isn't always one named here (each owner's own sites and repositories
were looked at again for a square mark).

### claude-code

**Not allowed.** Anthropic's terms ask for its approval of every use
and forbid any change of colour.

- Sources: Anthropic Trademark Guidelines,
  <https://www.anthropic.com/legal/trademark-guidelines> (effective
  Aug 1, 2024); the Agent SDK's branding guidelines,
  <https://code.claude.com/docs/en/agent-sdk/overview> ("Branding
  guidelines"), which are for products built on that SDK, which Yori
  isn't, and are given for context.
- Quoted, from the trademark guidelines:
  - "Our trademarks include our names, logos, brand elements, and anything we use to identify our goods and services."
  - "You may only use our trademarks as specifically permitted by us and only in materials we approve beforehand."
  - "We will supply an image (or images) of the trademark(s) for your use and specific requirements regarding size, pixels, spacing, and the like. No alterations of our trademarks (changes to color, font, proportion, or otherwise) are permitted."
  - "Maintain a reasonable space between each side of our trademark and other graphic or textual elements."
- Quoted, from the Agent SDK's branding guidelines, under "Not permitted": "Claude Code-branded ASCII art or visual elements that mimic Claude Code".
- (a) Naming at 12–16 px: only with Anthropic's approval beforehand, which we don't have. (b) Scaling: not addressed apart from "specific requirements regarding size" it would supply. (c) Dulling: forbidden ("changes to color").
- Official SVG: none published; the guidelines say Anthropic supplies the image.

### codex

**Unclear.** The owner's terms couldn't be read.

- Sources tried: <https://openai.com/brand/> (and its localised copies,
  such as <https://openai.com/cs-CZ/brand/>),
  <https://openai.com/policies/developer-apps-terms/> and
  <https://openai.com/policies/row-terms-of-use/>: each answered HTTP 403
  to every fetch on 2026-11-10, a plain request and the web-fetch tool
  alike. Read again the same day through the dev machine's own Chrome
  (the browser extension), as the owner asked: only another device's
  browser was connected, not this machine's, so the page wasn't opened
  and nothing more was read. A search engine's summaries of the brand page were seen but
  aren't quoted, since they aren't the page's words. Codex's repository
  (<https://github.com/openai/codex>, Apache-2.0) has no Codex mark.
- (a), (b), (c): not known.
- Official SVG: none obtained.
- To settle: once this machine's browser is connected, or someone opens
  <https://openai.com/brand/> in a browser, the row is checked again.
- Looked at again, through this
  machine's browser, for a mark only (the terms weren't judged again):
  the brand page offers OpenAI's own logos (the Blossom and the
  wordmark), and <https://openai.com/codex/> shows Codex's icon only as
  pictures (PNGs); no Codex SVG.

### gemini-cli

**Not allowed.** Google licenses its logos only on a request it
approves, and forbids altering them.

- Sources: Google's "Terms for using Google Brand Features",
  <https://partnermarketinghub.withgoogle.com/brands/google/trademarks-and-terms/terms-and-conditions/>
  (from <https://about.google/brand-resource-center/brand-terms>);
  "Trademark guidelines for proper usage",
  <https://partnermarketinghub.withgoogle.com/brands/google/trademarks-and-terms/trademark-guidelines-for-proper-usage/>
  (from <https://about.google/brand-resource-center/rules>); the Gemini
  brand's own pages,
  <https://partnermarketinghub.withgoogle.com/brands/google-gemini/brand-introduction/>,
  which send a visitor to a login page, so they couldn't be read; Gemini
  CLI's site terms, <https://geminicli.com/terms/>.
- Quoted, from the terms:
  - "To use Google logos or products in your work, click here to submit a request."
  - "So long as you do so, and provided that Google expressly approves your permission request, Google grants you a non-transferable, non-exclusive, royalty-free limited license to use Google’s Brand Features set forth in your corresponding Permission Request Form for the sole purpose and only for the materials set forth therein."
- Quoted, from the trademark guidelines:
  - "These guidelines use the term “Brand Feature” to refer to Google trademarks, logos, web pages, screenshots, or other distinctive features."
  - "Use only Google-approved artwork when using Google’s logos."
  - "Don’t remove, distort, or alter any element of a Google Brand Feature."
- Quoted, from Gemini CLI's site terms: "Access to and use of the Gemini CLI website (the “Website”) is subject to the Google Terms of Service." and "Gemini CLI is an open-source tool subject to the Apache 2.0 License."
- (a) Naming at 12–16 px: only with an approved request, which we don't have. (b) Scaling: not addressed. (c) Dulling: "alter any element" is forbidden.
- Official SVG: none obtained (the brand assets are behind the partner login).

### antigravity

**Not allowed.** Google licenses its logos only on a request it approves,
and forbids altering them. Checked 2026-11-21.

- Sources: <https://antigravity.google/> and <https://antigravity.google/favicon.svg>;
  Google's "Terms for using Google Brand Features" and "Trademark
  guidelines for proper usage" (quoted under [gemini-cli](#gemini-cli)).
- (a) Naming at 12–16 px: only with an approved request, which we don't
  have. (b) Scaling: not addressed. (c) Dulling: "alter any element" is
  forbidden.
- Official SVG: <https://antigravity.google/favicon.svg> (SHA-256
  `de7911c3d206a3d2fe3d5b4e76e84b185c581d7a259406f64db247b5b824f02e`) is
  refused (`<style>`, `<mask>` and ten `<filter>` Gaussian blurs that
  produce its colours); the inline `180 × 180` icon on
  <https://antigravity.google/> is refused (a PNG `<image>` inside a clip
  path). Neither can be converted mechanically without changing what it
  draws.

### opencode

**Not allowed at our sizes.** The guidelines publish the logo "for app
icons, avatars and other small spaces", but set a minimum size larger
than our boxes and forbid recolouring.

- Sources: OpenCode's brand guidelines, <https://opencode.ai/brand> (its
  Markdown copy, <https://opencode.ai/brand.md>, read alongside, says the
  same); the logo files under <https://opencode.ai/brand/files/>.
- Quoted:
  - "The logo on its own, for app icons, avatars and other small spaces. The square versions add padding for places that crop to a square."
  - "The logo's proportions are fixed at 4:5, and one stroke is a quarter of its width. Scale it in steps of 4 × 5px, so every edge and every stroke lands on a whole pixel."
  - Under "Minimum sizes": "At least 16 × 20px, with a 4px stroke. Any smaller and it blurs."
  - "Keep at least two strokes of space on every side of the logo and the wordmark."
  - Under "Do not": "Do not recolor the logo in new colors." and "Do not use low-contrast grey on grey."
  - "Plugins, providers and tools that work with OpenCode, and projects built with it, can say so. Use a badge or a partner lockup, and name your project so it is clear that it is yours."
  - "OpenCode and the OpenCode logo are trademarks of Anomaly. Do not use them to suggest that Anomaly endorses or sponsors you, in your product or company name, or on merchandise without permission."
- (a) Naming at 12–16 px: the only use by others the page describes is a
  badge or a partner lockup for plugins, tools and projects built with
  it; a 4:5 logo fitted to our 16 px box is 12.8 × 16 px (9.6 × 12 in
  the 12 px pane bar), under its minimum of 16 × 20 px. (b) Scaling:
  allowed in its steps of 4 × 5 px from that minimum, which our boxes
  can't meet. (c) Dulling: our dulling makes new greys of its ink, which
  "Do not recolor the logo in new colors" forbids.
- Official SVG: `opencode-logo-transparent-dark.svg` (SHA-256
  `502ff18efbef0432d8a702481669767c0738d744d18c45d6c3bd3b776d2d6a8e`)
  and `opencode-logo-transparent-light.svg` (SHA-256
  `8fb1cffb7171c85d4c12a8219250f31a397e316b53e94ca14c171452eb3efed7`)
  are within the bounds; `opencode-logo-dark.svg` and
  `opencode-logo-light.svg` are refused (a `<mask>`, with a `style`
  attribute in it).

### aider

**Unclear.** No terms found.

- Sources: <https://aider.chat/> (no brand, press or legal page linked;
  <https://aider.chat/brand> is a 404); its repository,
  <https://github.com/Aider-AI/aider> (Apache-2.0; checked at
  `5dc9490bb35f9729ef2c95d00a19ccd30c26339c`), which has no trademark
  file. Apache-2.0 covers the code's copyright, not the mark.
- (a), (b), (c): nothing published.
- Official SVG: the repository's `aider/website/assets/logo.svg` is
  refused: a `<filter>` first, and a `<style>` with an embedded font, and
  its letters are `<text>`.

### copilot-cli

**Not allowed.** GitHub asks for written permission for any use of its
logos and forbids changing their colour; Copilot has no mark of its own.

- Sources: GitHub's logo guidelines, <https://brand.github.com/foundations/logo>
  (where <https://github.com/logos> leads); Copilot's brand page,
  <https://brand.github.com/brand-identity/copilot>.
- Quoted, from Copilot's page: "Beginning in 2025, GitHub Copilot no longer has a standalone logo that heros the Copilot icon." and "Product-specific lockups like GitHub Copilot allow the product to build its own recognition while maintaining connection to the GitHub ecosystem."
- Quoted, from the logo guidelines:
  - "Use a permitted GitHub logo to inform others that your project integrates with GitHub."
  - "Do not modify the permitted GitHub logos, including changing the color, dimensions, or combining with other words or design elements."
  - "Do not use GitHub trademarks, logos, or artwork without GitHub’s prior written permission."
- (a) Naming at 12–16 px: Copilot's mark is a lockup with GitHub's
  name, which doesn't fit 12–16 px; GitHub's own logo may say a project
  integrates with GitHub, which names GitHub, not this program; anything
  else needs written permission. (b) Scaling: "dimensions" may not change.
  (c) Dulling: "changing the color" is forbidden.
- Official SVG: no standalone Copilot mark is published; GitHub's logo
  files (<https://brand.github.com/GitHub_Logos.zip>) weren't downloaded,
  since they are GitHub's mark.

### amp

**Unclear.** The owner publishes its logos but no terms of use.

- Sources: Amp's press kit, <https://ampcode.com/press-kit>; its terms of
  service, <https://ampcode.com/terms>.
- Quoted, from the press kit: "For press inquiries, please contact us at amp-devs@ampcode.com." It lists "Light Logo", "Dark Logo" and "App Icon" downloads and nothing on their use.
- Quoted, from the terms: "All of Amp’s trademarks, service marks, and trade names are proprietary to Amp or its affiliates."
- (a), (b), (c): not addressed.
- Official SVG: <https://ampcode.com/logo-dark.svg> (SHA-256
  `3c2a38b678b384d73558330e225498fb987e44895591dae22eac9826cc9b5e55`)
  and <https://ampcode.com/logo-light.svg> are within the bounds (a
  wordmark, 281 × 144); <https://ampcode.com/app-icon.svg> is refused (a
  `<filter>`, a drop shadow).

### cursor-cli

**Unclear.** The owner publishes its assets but no terms of use.

- Sources: Cursor's brand guidelines, <https://cursor.com/brand>; the
  assets it links,
  <https://ptht05hbb1ssoooe.public.blob.vercel-storage.com/assets/brand/cursor-brand-assets.zip>
  (no licence or terms file in it); its terms of service,
  <https://cursor.com/terms-of-service>, which say nothing of others
  using its marks.
- Quoted, from the brand page: "Resources to represent Cursor consistently and accurately." and "Refer to us as Cursor. Not Cursor AI or Cursor Code."
- Quoted, from the terms: "There are no implied licenses in these Terms and Anysphere reserves all rights to the Service not granted in these Terms."
- (a), (b), (c): not addressed.
- Official SVG: every SVG in the assets (`CUBE_2D_DARK.svg`,
  `CUBE_2D_LIGHT.svg`, `CUBE_25D.svg`, the lockups and the wordmark) is
  refused: a `<style>` sheet, its shapes coloured by `class`.

### goose

**Unclear.** No terms for goose's mark found; the project's one line on
it is for distributions of goose.

- Sources: <https://goose-docs.ai/> (no brand page;
  <https://goose-docs.ai/brand> is a 404); its repository,
  <https://github.com/aaif-goose/goose> (Apache-2.0; checked at
  `72b8db883ff827f5aa0a0955e2007d1407f5d9b9`), its `CUSTOM_DISTROS.md`;
  the Agentic AI Foundation's brand guidelines, <https://aaif.io/brand>,
  which are for the foundation's own marks; the Linux Foundation's
  trademark usage, <https://www.linuxfoundation.org/legal/trademark-usage>.
- Quoted, from goose-docs.ai: "goose is part of the Agentic AI Foundation at the Linux Foundation".
- Quoted, from `CUSTOM_DISTROS.md`, of custom distributions: "Not use "Goose" trademarks in ways that imply official endorsement".
- Quoted, from the Linux Foundation's trademark usage: "For purposes of this document, references to trademarks or marks include all trade and service marks and logos owned by The Linux Foundation legal entity. Projects operating as separately incorporated entities managed by The Linux Foundation have their own trademarks, policies and usage guidelines." and "A logo should not be displayed with color variations, or with other elements superimposed on top of the logo." No page found says whether goose's mark is the Linux Foundation's.
- (a), (b), (c): not addressed for goose; if the Linux Foundation's
  usage applies, its "color variations" line would rule out the dulling.
- Official SVG: the repository's `documentation/static/img/goose.svg`
  (SHA-256 `27cb1fef4a85a1779394dbfd0c7d5285d8cb6b120b36446b1cdbd9aad798da0b`)
  and `documentation/static/img/logo.svg` (SHA-256
  `c2ae4b0e5603791e869ed5bc34a60a709d1ec6343fc22f75d97937aaafafd7f7`)
  are within the bounds; `logo-codename-goose.svg` is refused (a
  `zoomAndPan` attribute). Seen drawn: `goose.svg` is the
  goose in black with no background, and `logo.svg` is the docs
  framework's own default logo, not goose's; the desktop app's icon,
  `ui/desktop/src/images/icon.svg`, the goose on a white rounded square,
  is the one shipped.

### qwen-code

**Unclear.** No brand terms found, and the owner's terms of service
couldn't be read.

- Sources: <https://qwen.ai/termsservice> (a page drawn by script: its
  text isn't in what the server sends, so it couldn't be read); Qwen
  Code's docs, <https://qwenlm.github.io/qwen-code-docs/en/users/support/tos-privacy/>,
  which say nothing of its marks; its repository,
  <https://github.com/QwenLM/qwen-code> (Apache-2.0; checked at
  `138185d78103624a34de716b26058a4b834986ed`).
- Quoted, from the repository's licence, which is about the code, not
  permission for the mark: "This License does not grant permission to use the trade names, trademarks, service marks, or product names of the Licensor, except as required for reasonable and customary use in describing the origin of the Work and reproducing the content of the NOTICE file."
- (a), (b), (c): nothing published.
- Official SVG: the repository's `packages/desktop/bootstrap/qwen-code-logo.svg`
  (SHA-256 `24156c849c9124505e13b38c6583a9d5d85a1f57d996c324d967f480a4d88696`)
  is within the bounds.

### crush

**Unclear.** No brand terms published; the licence withholds trademark
rights but grants none.

- Sources: <https://charm.land/> (<https://charm.land/brand>, where
  charm.sh/brand leads, is a 404); the repository,
  <https://github.com/charmbracelet/crush> (FSL-1.1-MIT; checked at
  `1b37350c8afb8d905cfa67a941ba495d554d4141`), its `LICENSE.md`.
- Quoted, from `LICENSE.md`, under "Trademarks": "Except for displaying the License Details and identifying us as the origin of the Software, you have no right under these Terms and Conditions to use our trademarks, trade names, service marks or product names."
- (a), (b), (c): nothing published.
- Official SVG: none; the README's logo is a PNG
  (<https://stuff.charm.sh/crush/charm-crush.png>).

### droid

**Unclear.** No brand terms published.

- Sources: <https://factory.com/> (factory.ai redirects there;
  `/brand`, `/press`, `/press-kit` and `/media-kit` are 404s); its terms,
  <https://factory.com/terms>, which say nothing of others using its
  marks; its repository, <https://github.com/Factory-AI/factory>
  (no licence; checked at `892925c655a97e7a0bc7d558236015ebb22cb214`).
- Quoted, from the repository's README, under "License": "Copyright © 2025-2026 Factory AI. All rights reserved."
- (a), (b), (c): nothing published.
- Official SVG: none of Droid's (the repository's Droid logos are PNGs,
  `docs/images/droid_logo_cli.png`); `docs/logo/dark.svg` is the
  company's wordmark for its docs, not this program's mark (within the
  bounds, SHA-256
  `6da8498b22f6fc9d824ef8ba26f7352b292f8a20e75fcfeb5f6e09c2d821b16c`).

### vscode

**Not allowed.** Microsoft's guidelines need an express license for its
product icons, and the VS Code page's allowed uses are documentation,
news and links to its site.

- Sources: VS Code's icon and name guidelines,
  <https://code.visualstudio.com/brand>, and its icon pack,
  <https://code.visualstudio.com/assets/branding/visual-studio-code-icons.zip>
  (version 2021-06-21); Microsoft's Trademark and Brand Guidelines,
  <https://www.microsoft.com/en-us/legal/intellectualproperty/trademarks>.
- Quoted, from the VS Code page, under "Things we're ok with": "Using the icon in a documentation or tutorial (in both text and video formats), blog post, news article about Visual Studio Code." and "Using the icon to link to our website (code.visualstudio.com)."
- Under "Things we're not ok with": "Using the icon to identify or promote your own product, service, application, VS Code extension, blog, podcast, newsletter, video, channel, etc.", "Creating a modified version of the icon, for example:" and "Stretching the icon, changing the icon’s aspect ratio, or deforming the “fish”."
- "Make sure that the amount of clearing space around the icon from its nearest edge is equivalent to 25% scale of the “fish” motif."
- Under "Action buttons and links", beside a picture of a button with the icon and the words: "Open in VS Code" and "Use this option when there's only one option to open the file/project in VS Code."
- Quoted, from Microsoft's guidelines: "However, our logos, app and product icons, illustrations, photographs, videos, and designs can never be used without an express license."
- (a) Naming at 12–16 px: not among the allowed uses, and an express
  license is needed. The page's "Open in VS Code" button is the one
  in-app use it shows: a whole button of its design, icon and words,
  not the mark on its own in the places the app draws it, and copying its
  design is D12's question. (b) Scaling: not addressed but for its
  clear space and keeping its aspect ratio. (c) Dulling: "a modified
  version of the icon" isn't OK; colour isn't named among the examples.
- Official SVG: the pack's `vscode.svg` is refused (a `<mask>` first,
  with `<filter>`s and a `style` attribute), as is `vscode-alt.svg`
  (a `filter=` first, with a `<mask>`).
