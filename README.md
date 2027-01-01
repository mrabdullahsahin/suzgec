<p align="center"><img src="brand/wordmark.svg" alt="Süzgeç" height="96"></p>

Süzgeç is a free, source-available desktop RSS reader for Mac, Windows and Linux that needs no account. It collects sites, podcasts and YouTube channels in one list and filters them by the rules you write. Your articles stay on your computer.

The name is Turkish for *strainer*, and is pronounced /syzˈɟetʃ/.

**[Download](https://mrabdullahsahin.github.io/suzgec/en/#indir)** · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Türkçe](README.tr.md)

![Süzgeç showing a list of articles and an open article](site/assets/shots/okuyucu-en.webp)

## What it does

- Reads RSS, Atom and JSON Feed, finds the feed from a site's address, and imports and exports OPML
- Searches with a query language similar to that of FreshRSS: `intitle:`, `author:`, `#label`, `pubdate:P1W`, `OR`, `-`, `/regex/` ([reference](docs/SORGU-DILI.md), in Turkish)
- Saves searches, and uses rules to mark new articles as read, label them or notify you
- Makes a feed from a page without one when you click a headline (XPath), and reads JSON sources
- Follows YouTube channels without an API key, and without Shorts if you like
- Plays podcasts and remembers where you stopped
- Runs isolated WebAssembly plugins ([guide](docs/EKLENTI.md), in Turkish)

The app speaks Turkish, English and German.

## Build from source

You need Node 22, rustup and [Tauri's system dependencies](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run dev      # run the app
npm run build    # create the installers
```

Code layout, tests and release steps are in [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

[PolyForm Shield 1.0.0](LICENSE.md). In short: use Süzgeç anywhere, including at work, and change and share it freely, but do not offer it, or a product built from it, in competition with Süzgeç. The license text is what counts, not this summary.

This is not an open source license as defined by the OSI, because it limits competing products.

The name and logo are covered by [TRADEMARKS.md](TRADEMARKS.md). Licenses of the included libraries are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
