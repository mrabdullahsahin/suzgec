CREATE TABLE categories (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    sort INTEGER NOT NULL DEFAULT 0
);

-- AUTOINCREMENT: silinen feed'in numarası, süren bir yenileme varken yenisine geçmesin.
CREATE TABLE feeds (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    category_id     INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    url             TEXT NOT NULL UNIQUE,
    site_url        TEXT NOT NULL DEFAULT '',
    title           TEXT NOT NULL DEFAULT '',
    title_locked    INTEGER NOT NULL DEFAULT 0,
    description     TEXT NOT NULL DEFAULT '',
    kind            TEXT NOT NULL DEFAULT 'rss',
    scrape_config   TEXT,
    icon            TEXT,
    etag            TEXT,
    last_modified   TEXT,
    refresh_sec     INTEGER,
    next_fetch_at   INTEGER NOT NULL DEFAULT 0,
    last_fetch_at   INTEGER,
    last_content_at INTEGER,
    error_count     INTEGER NOT NULL DEFAULT 0,
    last_error      TEXT,
    keep_days       INTEGER,
    keep_max        INTEGER,
    fetch_full      INTEGER NOT NULL DEFAULT 0,
    muted           INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX feeds_due ON feeds(next_fetch_at);

CREATE TABLE entries (
    id             INTEGER PRIMARY KEY,
    feed_id        INTEGER NOT NULL REFERENCES feeds(id) ON DELETE CASCADE,
    guid           TEXT NOT NULL,
    title          TEXT NOT NULL DEFAULT '',
    author         TEXT NOT NULL DEFAULT '',
    link           TEXT NOT NULL DEFAULT '',
    content        TEXT NOT NULL DEFAULT '',
    text           TEXT NOT NULL DEFAULT '',
    full_content   TEXT,
    categories     TEXT NOT NULL DEFAULT '[]',
    image          TEXT,
    published_at   INTEGER NOT NULL,
    fetched_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL,
    last_seen_at   INTEGER NOT NULL,
    content_hash   TEXT NOT NULL,
    is_read        INTEGER NOT NULL DEFAULT 0,
    is_starred     INTEGER NOT NULL DEFAULT 0,
    user_at        INTEGER,
    enclosure      TEXT,
    video_id       TEXT,
    play_pos       REAL NOT NULL DEFAULT 0,
    -- Kurallar henüz uygulanmadı; uygulama tam o sırada kapanırsa sonraki yenileme tamamlar.
    rules_pending  INTEGER NOT NULL DEFAULT 1,
    UNIQUE (feed_id, guid)
);
CREATE INDEX entries_time ON entries(published_at DESC, id DESC);
CREATE INDEX entries_feed_time ON entries(feed_id, published_at DESC, id DESC);
CREATE INDEX entries_unread ON entries(published_at DESC, id DESC) WHERE is_read = 0;
CREATE INDEX entries_feed_unread ON entries(feed_id, published_at DESC, id DESC) WHERE is_read = 0;
CREATE INDEX entries_pending ON entries(feed_id) WHERE rules_pending = 1;
CREATE INDEX entries_starred ON entries(published_at DESC, id DESC) WHERE is_starred = 1;

-- İçerik fold() ile katlanarak yazılır; dizin metnin kopyasını tutmaz.
CREATE VIRTUAL TABLE entries_fts USING fts5(
    title, author, body,
    content = '', contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);
CREATE TRIGGER entries_ai AFTER INSERT ON entries BEGIN
    INSERT INTO entries_fts(rowid, title, author, body)
    VALUES (new.id, fold(new.title), fold(new.author), fold(new.text));
END;
CREATE TRIGGER entries_ad AFTER DELETE ON entries BEGIN
    DELETE FROM entries_fts WHERE rowid = old.id;
END;
CREATE TRIGGER entries_au AFTER UPDATE OF title, author, text ON entries BEGIN
    UPDATE entries_fts SET title = fold(new.title), author = fold(new.author), body = fold(new.text)
    WHERE rowid = new.id;
END;

CREATE TABLE labels (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE
);
CREATE TABLE entry_labels (
    entry_id INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    label_id INTEGER NOT NULL REFERENCES labels(id) ON DELETE CASCADE,
    PRIMARY KEY (entry_id, label_id)
) WITHOUT ROWID;
CREATE INDEX entry_labels_label ON entry_labels(label_id, entry_id);

CREATE TABLE saved_queries (
    id    INTEGER PRIMARY KEY,
    name  TEXT NOT NULL COLLATE NOCASE UNIQUE,
    query TEXT NOT NULL,
    sort  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE rules (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    query   TEXT NOT NULL,
    actions TEXT NOT NULL DEFAULT '{}',
    enabled INTEGER NOT NULL DEFAULT 1,
    sort    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE plugins (
    id      TEXT PRIMARY KEY,
    name    TEXT NOT NULL,
    wasm    BLOB NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;
