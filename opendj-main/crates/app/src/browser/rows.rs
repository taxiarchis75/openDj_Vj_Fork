//! The track list's rows: data, notices, filling and sorting.

use super::*;

/// How long typing may pause before the search rebuilds the list.
pub(super) const SEARCH_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(100);

/// One row as `fill_rows` leaves it: everything needed to build its
/// `TrackRow` on demand, when the row is shown or patched, instead of
/// building every row on every search, sort or folder change. At
/// ~100k tracks the cell formatting for rows nobody sees was the freeze.
#[derive(Clone)]
pub(super) struct RowBase {
    title: SharedString,
    artist: SharedString,
    album: SharedString,
    genre: SharedString,
    bpm: f64,
    key: SharedString,
    duration: f64,
    rating: i32,
    list: columns::InList,
    track: Option<Arc<Track>>,
    crates: Option<Rc<Vec<String>>>,
    prep: columns::PrepFacts,
    cover: Option<slint::Image>,
    color: slint::Color,
    has_color: bool,
    deck: i32,
    key_match: bool,
    key_shift: i32,
    hq_state: i32,
    hq: f32,
    played: SharedString,
    /// A grid in tempo sections, so the BPM shows a `~`.
    dynamic: bool,
    unanalysed: bool,
    fade: bool,
    missing: bool,
    available: bool,
    streamed: bool,
    set_start: bool,
}

enum RowsState {
    Lazy {
        bases: Vec<RowBase>,
        /// Rows already built (shown or patched), kept until the next fill.
        built: HashMap<usize, TrackRow>,
        camelot: bool,
        ids: Vec<i32>,
    },
    /// Whole rows handed over as they were (the store lists).
    Ready(Vec<TrackRow>),
}

/// The track list's model: rows are built only when asked for and kept
/// until the next fill replaces them.
pub(super) struct TrackRowsModel {
    state: RefCell<RowsState>,
    notify: slint::ModelNotify,
}

impl Default for TrackRowsModel {
    fn default() -> Self {
        Self {
            state: RefCell::new(RowsState::Lazy {
                bases: Vec::new(),
                built: HashMap::new(),
                camelot: false,
                ids: Vec::new(),
            }),
            notify: Default::default(),
        }
    }
}

impl TrackRowsModel {
    /// Whole rows, as the store lists hand over.
    pub(super) fn set_vec(&self, rows: Vec<TrackRow>) {
        *self.state.borrow_mut() = RowsState::Ready(rows);
        self.notify.reset();
    }

    /// Snapshots from a fill: nothing is built until a row is asked for.
    pub(super) fn set_bases(&self, bases: Vec<RowBase>, camelot: bool, ids: Vec<i32>) {
        *self.state.borrow_mut() = RowsState::Lazy {
            bases,
            built: HashMap::new(),
            camelot,
            ids,
        };
        self.notify.reset();
    }

    /// A track's tags changed in place: refresh its snapshot from the
    /// track and drop its built row, so the next build shows the new
    /// tags without rebuilding the whole list. The cover is given up
    /// (its key follows the album) for `poll_art` to find again; deck,
    /// played and prep facts stay as the fill took them.
    pub(super) fn update_track(&self, row: usize, track: &Track) {
        let mut found = false;
        if let RowsState::Lazy { bases, built, .. } = &mut *self.state.borrow_mut() {
            let Some(base) = bases.get_mut(row) else {
                return;
            };
            base.title = track.title.clone().into();
            base.artist = track.artist.clone().into();
            base.album = track.album.clone().into();
            base.genre = track.genre.clone().into();
            base.bpm = track.bpm;
            base.key = track.key.clone().into();
            base.duration = track.duration;
            base.rating = track.rating as i32;
            base.dynamic = track.grid.is_dynamic();
            base.unanalysed = unanalysed(track);
            base.missing = track.info.missing;
            let color = track.info.color;
            base.has_color = color.is_some();
            base.color = color
                .map(|c| slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8))
                .unwrap_or_default();
            base.cover = None;
            base.track = Some(Arc::new(track.clone()));
            built.remove(&row);
            found = true;
        }
        if found {
            self.notify.row_changed(row);
        }
    }

    /// Patches a row already built, without building one: a row never
    /// built is left as it is, with no notification. For tidying rows
    /// scrolling away, which nobody is looking at (a row scrolled back
    /// is built again by whoever asks for it).
    pub(super) fn patch_built(&self, row: usize, patch: impl FnOnce(&mut TrackRow)) {
        match &mut *self.state.borrow_mut() {
            RowsState::Lazy { built, .. } => {
                if let Some(r) = built.get_mut(&row) {
                    patch(r);
                }
            }
            RowsState::Ready(rows) => {
                if let Some(r) = rows.get_mut(row) {
                    patch(r);
                }
            }
        }
    }

    fn build(&self, row: usize) -> Option<TrackRow> {
        let (base, camelot, ids) = {
            let state = self.state.borrow();
            match &*state {
                RowsState::Ready(rows) => return rows.get(row).cloned(),
                RowsState::Lazy {
                    bases,
                    built,
                    camelot,
                    ids,
                } => {
                    if let Some(r) = built.get(&row) {
                        return Some(r.clone());
                    }
                    (bases.get(row)?.clone(), *camelot, ids.clone())
                }
            }
        };
        let mut track_row = TrackRow {
            has_cover: base.cover.is_some(),
            cover: base.cover.clone().unwrap_or_default(),
            title: base.title.clone(),
            artist: base.artist.clone(),
            album: base.album.clone(),
            genre: base.genre.clone(),
            length: short_time(base.duration),
            // ~ marks a grid in tempo sections, as VirtualDJ does.
            bpm: if base.bpm > 0.0 {
                format!("{}{:.1}", if base.dynamic { "~" } else { "" }, base.bpm).into()
            } else {
                SharedString::new()
            },
            key: show_key(&base.key, camelot).into(),
            key_match: base.key_match,
            key_wheel: key_wheel(&base.key),
            key_shift: base.key_shift,
            rating: base.rating,
            deck: base.deck,
            available: base.available,
            missing: base.missing,
            has_color: base.has_color,
            color: base.color,
            action: SharedString::new(),
            cells: Default::default(),
            wave: Default::default(),
            has_wave: false,
            cues: Default::default(),
            analysing: 0,
            hq_state: base.hq_state,
            hq: base.hq,
            unanalysed: base.unanalysed,
            fade: base.fade,
            streamed: base.streamed,
            set_start: base.set_start,
            played: base.played.clone(),
            // Filled in by `show_row_fetches`.
            fetching: false,
            fetch: 0.0,
            fetch_failed: false,
        };
        track_row.cells = columns::row_cells(
            &ids,
            &track_row,
            base.track.as_deref(),
            base.crates.as_deref().map(|c| c.as_slice()),
            base.list,
            base.prep.clone(),
        );
        if let RowsState::Lazy { bases, built, .. } = &mut *self.state.borrow_mut() {
            if row < bases.len() {
                built.insert(row, track_row.clone());
            }
        }
        Some(track_row)
    }
}

impl slint::Model for TrackRowsModel {
    type Data = TrackRow;

    fn row_count(&self) -> usize {
        match &*self.state.borrow() {
            RowsState::Lazy { bases, .. } => bases.len(),
            RowsState::Ready(rows) => rows.len(),
        }
    }

    fn row_data(&self, row: usize) -> Option<TrackRow> {
        self.build(row)
    }

    fn set_row_data(&self, row: usize, data: TrackRow) {
        match &mut *self.state.borrow_mut() {
            RowsState::Ready(rows) => {
                if row < rows.len() {
                    rows[row] = data;
                }
            }
            RowsState::Lazy { bases, built, .. } => {
                if row < bases.len() {
                    built.insert(row, data);
                }
            }
        }
        self.notify.row_changed(row);
    }

    fn model_tracker(&self) -> &dyn slint::ModelTracker {
        &self.notify
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Sorts by keys computed once per row, instead of recomputing them on
/// every comparison (the Crates and Key columns used to join, lowercase
/// and parse per comparison).
fn sort_by_keys<T, K: Ord>(data: &mut Vec<T>, keys: &[K], ascending: bool) {
    let mut order: Vec<usize> = (0..data.len()).collect();
    order.sort_by(|&a, &b| {
        let o = keys[a].cmp(&keys[b]);
        if ascending {
            o
        } else {
            o.reverse()
        }
    });
    let mut taken: Vec<Option<T>> = data.drain(..).map(Some).collect();
    data.extend(
        order
            .into_iter()
            .map(|i| taken[i].take().expect("every row once")),
    );
}

impl Browser {
    /// The tracks of the selected node, with Spotify tracks matched to the
    /// collection.
    pub(super) fn row_data(&self) -> Vec<RowData<'_>> {
        let local = |id: usize| {
            let t = &self.library[id];
            RowData {
                title: &t.title,
                artist: t.artist.clone(),
                album: &t.album,
                genre: &t.genre,
                bpm: t.bpm,
                key: &t.key,
                duration: t.duration,
                rating: t.rating,
                local: Some(id),
                stream: None,
                list: Default::default(),
            }
        };
        // An imported list with streamed tracks standing in it: those the
        // collection has now show as its tracks.
        if let Some(placed) = &self.placed.entries {
            let found = self.placed_matches();
            let lists = &self.placed.lists;
            return placed
                .iter()
                .zip(lists)
                .map(|(p, &list)| RowData {
                    list,
                    ..match *p {
                        streamed::Placed::Track(i) => local(i),
                        streamed::Placed::Streamed(n) => match found[n] {
                            Some(id) => RowData {
                                stream: Some(n),
                                ..local(id)
                            },
                            None => {
                                let t = &self.placed.tracks[n].1;
                                RowData {
                                    title: &t.title,
                                    artist: t.artist(),
                                    album: &t.album,
                                    genre: "",
                                    bpm: t.bpm,
                                    key: &t.key,
                                    duration: t.duration,
                                    rating: 0,
                                    local: None,
                                    stream: Some(n),
                                    list: Default::default(),
                                }
                            }
                        },
                    }
                })
                .collect();
        }
        // One of the DJ's lists or a history session: each track with its
        // place, and in a session when it was played.
        if let (Some(Contents::Playlist(id)), Some(db)) = (
            self.nodes.get(self.current_node).map(|n| &n.contents),
            &self.db,
        ) {
            let history = self.nodes[self.current_node].history;
            let tracks = db.playlist_tracks(*id).unwrap_or_default();
            let times = if history {
                db.playlist_times(*id).unwrap_or_default()
            } else {
                Vec::new()
            };
            return tracks
                .into_iter()
                .enumerate()
                .filter_map(|(n, t)| {
                    let i = *self.index_of.get(&t)?;
                    Some(RowData {
                        list: columns::InList {
                            order: n + 1,
                            played_at: times.get(n).copied().flatten(),
                            set_start: false,
                        },
                        ..local(i)
                    })
                })
                .collect();
        }
        // A day of history: its sets one after another, numbered through,
        // each set after the first marked where it starts.
        if let (Some(Contents::HistoryDay(sets)), Some(db)) = (
            self.nodes.get(self.current_node).map(|n| &n.contents),
            &self.db,
        ) {
            let mut rows = Vec::new();
            for (s, id) in sets.iter().enumerate() {
                let tracks = db.playlist_tracks(*id).unwrap_or_default();
                let times = db
                    .playlist_times(*id)
                    .ok()
                    .filter(|t| t.len() == tracks.len())
                    .unwrap_or_default();
                let mut first = s > 0;
                for (n, t) in tracks.into_iter().enumerate() {
                    let Some(&i) = self.index_of.get(&t) else {
                        continue;
                    };
                    rows.push(RowData {
                        list: columns::InList {
                            order: rows.len() + 1,
                            played_at: times.get(n).copied().flatten(),
                            set_start: std::mem::take(&mut first),
                        },
                        ..local(i)
                    });
                }
            }
            return rows;
        }
        let Some(key) = self.current_playlist() else {
            return self
                .node_tracks(self.current_node)
                .into_iter()
                .map(local)
                .collect();
        };
        let Some(tracks) = self.shown_stream().and_then(|st| st.state.tracks.get(key)) else {
            return Vec::new();
        };
        tracks
            .iter()
            .zip(self.spotify_matches(tracks))
            .enumerate()
            .map(|(n, (sp, found))| {
                match found {
                    // Show what Spotify calls it, with what the collection knows.
                    Some(id) => RowData {
                        title: &sp.title,
                        artist: sp.artist(),
                        album: &sp.album,
                        duration: sp.duration,
                        stream: Some(n),
                        ..local(id)
                    },
                    None => RowData {
                        title: &sp.title,
                        artist: sp.artist(),
                        album: &sp.album,
                        genre: "",
                        bpm: sp.bpm,
                        key: &sp.key,
                        duration: sp.duration,
                        rating: 0,
                        local: None,
                        stream: Some(n),
                        list: Default::default(),
                    },
                }
            })
            .collect()
    }

    /// What the list says instead of rows while a playlist loads or fails.
    pub(super) fn list_notice(&self) -> String {
        if matches!(self.tree, ALBUMS | MIXED_SETS) && self.nodes.is_empty() {
            return if self.tree == ALBUMS {
                "Choose your albums folder in Settings › Library."
            } else {
                "Choose your Recordings folder in Settings › Library. It holds your own recordings and other DJ mixes."
            }
            .into();
        }
        if self.tree == FILES {
            let f = &self.files;
            return if self.nodes.is_empty() {
                "No folders to show.".into()
            } else if f.dir.is_none() {
                "Pick a folder on the left.".into()
            } else if f.paths.is_empty() && f.reading {
                "Reading…".into()
            } else if f.paths.is_empty() && f.recursive {
                "No music in this folder or its subfolders.".into()
            } else if f.paths.is_empty() {
                "No music in this folder. Turn on Include subfolders to see what's below it.".into()
            } else {
                String::new()
            };
        }
        let Some(key) = self.current_playlist() else {
            return String::new();
        };
        let Some(st) = self.shown_stream().map(|st| &st.state) else {
            return String::new();
        };
        if let Some(e) = st.errors.get(key) {
            e.clone()
        } else if st.loading.contains(key) && !st.tracks.contains_key(key) {
            "Loading…".into()
        } else if st.tracks.get(key).is_some_and(|t| t.is_empty()) {
            "This playlist is empty.".into()
        } else {
            String::new()
        }
    }

    /// Whether the list shows near misses because nothing matched the
    /// search as typed.
    pub(super) fn set_close_matches(&self, close: bool) {
        if let Some(app) = self.app.upgrade() {
            app.global::<LibraryEdit>().set_close_matches(close);
        }
    }

    pub(super) fn refresh_rows(&mut self) {
        self.fill_rows();
        self.follow_view();
    }

    /// Applies a typed search once typing pauses: until then the list
    /// keeps showing the previous results instead of rebuilding per
    /// keystroke. The store lists search immediately (see `on_search`),
    /// so a pending text there is dropped.
    pub fn poll_search(&mut self) {
        if self.search_pending.is_none() {
            return;
        }
        let (text, at) = self.search_pending.clone().expect("checked above");
        if is_stores(self.tree) {
            self.search_pending = None;
            return;
        }
        if at > std::time::Instant::now() {
            return;
        }
        self.search_pending = None;
        // Clearing the search box: keep the clicked track current at its
        // place in the full list instead of jumping back to the first row.
        let cleared = text.is_empty() && !self.search.is_empty();
        self.search = text.clone();
        self.search_catalog(&text);
        if cleared {
            self.refresh_rows_keeping_current();
        } else {
            self.refresh_rows();
        }
    }

    pub(super) fn fill_rows(&mut self) {
        if let Some(app) = self.app.upgrade() {
            app.global::<WantedUi>().set_shown(self.shows_wanted());
        }
        if self.shows_store_rows() {
            self.set_close_matches(false);
            // The Quarantine page has Library Health's columns.
            if self.shows_quarantine() {
                self.follow_list_sort();
            }
            self.refresh_store_rows();
            return;
        }
        self.load_placed();
        self.follow_list_sort();
        // Collection tracks are searched with the full syntax, filters
        // included; Spotify tracks the collection doesn't have, by their
        // names, and only while nothing is filtered.
        let q = Query::parse(&self.full_search());
        let cx = self.context();
        let needle = query::fold(&self.search);
        let filtering = self.filtering();
        let all = self.row_data();
        // What the service found for the words is listed as it came.
        let found = self.shows_catalog_search();
        let keep = |q: &Query, r: &RowData| match r.local {
            _ if q.is_empty() || found => true,
            Some(id) => q.matches(&self.library[id], &self.indexed[id], &cx),
            None if filtering => false,
            None => [r.title, &r.artist, r.album]
                .iter()
                .any(|t| query::fold(t).contains(&needle)),
        };
        let mut kept: Vec<bool> = all.iter().map(|r| keep(&q, r)).collect();
        // Nothing as typed: a letter off, and the count says so.
        let mut close = false;
        if !self.search.trim().is_empty() && !kept.contains(&true) {
            if let Some(loose) = q.loosened() {
                kept = all.iter().map(|r| keep(&loose, r)).collect();
                close = kept.contains(&true);
            }
        }
        self.set_close_matches(close);
        let mut data: Vec<RowData> = all
            .into_iter()
            .zip(kept)
            .filter_map(|(r, k)| k.then_some(r))
            .collect();
        // A Spotify playlist keeps its own order until a column is clicked.
        // So does a folder in Files, in file name order, and an album.
        // Copies stay in their groups, the one kept first.
        let dupes = self.dupe_view();
        let keep_order = ((self.current_playlist().is_some()
            || self.placed.entries.is_some()
            || matches!(self.tree, FILES | ALBUMS | MIXED_SETS))
            && self.sort_column < 0)
            || dupes.is_some();
        let fade = dupes.map(|case| self.dupe_faded(case)).unwrap_or_default();
        if !keep_order {
            let library = &self.library;
            match self.sort_column {
                // Keys computed once per row (see `sort_by_keys`): joining
                // and lowercasing crate names, or parsing keys, on every
                // comparison dominated sorting a large library. Tracks in
                // no crate last; Spotify tracks it doesn't have go last too.
                columns::CRATES => {
                    let keys: Vec<(bool, String)> = data
                        .iter()
                        .map(|r| {
                            let x = r
                                .local
                                .and_then(|i| self.crates.get(&library[i].id))
                                .map(|c| c.join(", "))
                                .unwrap_or_default();
                            (x.is_empty(), x.to_lowercase())
                        })
                        .collect();
                    sort_by_keys(&mut data, &keys, self.ascending);
                }
                columns::KEY_ID => {
                    let keys: Vec<(u8, bool)> = data
                        .iter()
                        .map(|r| columns::key_order(r.key, self.camelot))
                        .collect();
                    sort_by_keys(&mut data, &keys, self.ascending);
                }
                _ => {
                    data.sort_by(|a, b| {
                        use std::cmp::Ordering;
                        let o = match self.sort_column {
                            columns::ARTIST => a.artist.cmp(&b.artist),
                            columns::TITLE_ID => a.title.cmp(b.title),
                            columns::ALBUM => a.album.cmp(b.album),
                            columns::GENRE => a.genre.cmp(b.genre),
                            columns::BPM => a.bpm.total_cmp(&b.bpm),
                            columns::LENGTH => a.duration.total_cmp(&b.duration),
                            columns::RATING_ID => a.rating.cmp(&b.rating),
                            columns::ORDER => a.list.order.cmp(&b.list.order),
                            columns::PLAYED_AT => a.list.played_at.cmp(&b.list.played_at),
                            id => match (a.local, b.local) {
                                (Some(x), Some(y)) => {
                                    columns::compare(id, &library[x], &library[y])
                                }
                                (Some(_), None) => Ordering::Less,
                                (None, Some(_)) => Ordering::Greater,
                                (None, None) => Ordering::Equal,
                            },
                        };
                        if self.ascending {
                            o
                        } else {
                            o.reverse()
                        }
                    });
                }
            }
        }
        let art = &self.art;
        let library = &self.library;
        let ids = self.columns.ids();
        // Snapshots only: a row's `TrackRow` (its cells included) is built
        // when the row is shown or patched (see `TrackRowsModel`), so a
        // search, sort or folder change over a large library doesn't
        // format cells for rows nobody sees.
        let bases: Vec<RowBase> = data
            .iter()
            .map(|r| {
                let cover = r.local.and_then(|id| art.peek(&library[id]));
                let color = r.local.and_then(|id| library[id].info.color);
                // From what is known already; the rows in view look at the
                // disk in `show_hq_marks`.
                let (hq_state, hq) = r
                    .local
                    .map_or((0, 0.0), |id| self.hq_mark(&library[id], &mut 0));
                RowBase {
                    title: r.title.into(),
                    artist: r.artist.clone().into(),
                    album: r.album.into(),
                    genre: r.genre.into(),
                    bpm: r.bpm,
                    key: r.key.into(),
                    duration: r.duration,
                    rating: r.rating as i32,
                    list: r.list,
                    track: r.local.map(|id| library[id].clone()),
                    crates: r
                        .local
                        .and_then(|id| self.crates.get(&library[id].id))
                        .map(|c| Rc::new(c.clone())),
                    prep: r
                        .local
                        .map_or_else(Default::default, |id| self.prep_facts(&library[id], &ids)),
                    cover,
                    has_color: color.is_some(),
                    color: color
                        .map(|c| {
                            slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
                        })
                        .unwrap_or_default(),
                    deck: r
                        .local
                        .and_then(|id| {
                            let id = self.library[id].id;
                            self.loaded.iter().position(|l| *l == Some(id))
                        })
                        .map(|d| d as i32)
                        .unwrap_or(-1),
                    key_match: self.mixes_with_deck(r.key),
                    key_shift: self.key_shift_to_deck(r.key),
                    hq_state,
                    hq,
                    played: r
                        .local
                        .map(|id| self.played.time_of(library[id].id))
                        .unwrap_or_default()
                        .into(),
                    dynamic: r.local.is_some_and(|id| library[id].grid.is_dynamic()),
                    unanalysed: r.local.is_some_and(|id| unanalysed(&library[id])),
                    fade: r.local.is_some_and(|id| fade.contains(&library[id].id)),
                    missing: r.local.is_some_and(|id| library[id].info.missing),
                    available: r.local.is_some(),
                    streamed: r.stream.is_some(),
                    // Only while the day is in play order.
                    set_start: r.list.set_start && self.sort_column == columns::ORDER,
                }
            })
            .collect();
        let total: f64 = data.iter().map(|r| r.duration).sum();
        let mut summary = total_time(total);
        if (self.current_playlist().is_some() || self.placed.entries.is_some()) && !data.is_empty()
        {
            let have = data.iter().filter(|r| r.local.is_some()).count();
            summary = format!("{summary} · {have} in your library");
        }
        if let Some(note) = self.export_note() {
            summary = format!("{summary} · {note}");
        }
        if self.tree == FILES && self.files.reading && !data.is_empty() {
            summary = format!(
                "{summary} · reading {} of {}…",
                data.len(),
                self.files.paths.len()
            );
        }
        let notice = self.list_notice();
        let streams: Vec<Option<usize>> = data.iter().map(|r| r.stream).collect();
        let picked = self.picked_tracks();
        self.rows = data.iter().map(|r| r.local).collect();
        self.stream_rows = streams;
        // The same tracks stay picked, where the list still shows them.
        self.repick(&picked);
        if let Some(app) = self.app.upgrade() {
            let current = app.get_current_track();
            app.set_folder_duration(summary.into());
            app.set_list_notice(notice.into());
            self.list.set_bases(bases, self.camelot, ids);
            self.wave_rows.clear();
            self.fill_waves();
            self.analysis_shown.marks.clear();
            self.mark_analysis_rows();
            app.set_tracks(ModelRc::from(self.list.clone()));
            // Copies are listed in their groups, whatever the sort.
            app.set_sort_column(if dupes.is_some() {
                -1
            } else {
                self.sort_column
            });
            app.set_sort_ascending(self.ascending);
            if current >= self.rows.len() as i32 {
                app.set_current_track(-1);
            }
        }
        self.refresh_album_ui();
        // A check's page counts the tracks listed, so it follows the list.
        if self.shown_check().is_some() {
            self.refresh_health_ui();
        }
    }

    /// Sets the sort and columns up for the node shown: one of the DJ's
    /// lists or a history session opens in its own order, and a session
    /// shows its own columns (the play order and times first).
    pub(super) fn follow_list_sort(&mut self) {
        let node = self.nodes.get(self.current_node);
        let list = node
            .and_then(|n| match &n.contents {
                // A crate has no order of its own: it keeps the collection's sort.
                Contents::Playlist(_) if n.kind == KIND_CRATE => None,
                Contents::Playlist(id) => Some(*id),
                // Keyed apart from the lists by its first set.
                Contents::HistoryDay(sets) => sets.first().map(|id| -id),
                _ => None,
            })
            .filter(|_| self.tree == COLLECTION);
        let history = list.is_some() && node.is_some_and(|n| n.history);
        let prep = self.prep_stash.is_some()
            || node.is_some_and(|n| matches!(n.contents, Contents::Stage(Stage::Triage)));
        let area = self.health_view
            && node.is_some_and(|n| {
                matches!(
                    n.contents,
                    Contents::Health(Some(_))
                        | Contents::Area(_)
                        | Contents::Ignored
                        | Contents::Quarantine
                )
            });
        let kind = if history {
            columns::Columns::History
        } else if area {
            columns::Columns::Health
        } else if prep {
            columns::Columns::Prep
        } else {
            columns::Columns::Lists
        };
        if self.columns.show(kind) {
            self.refresh_column_ui();
        }
        if self.tree != COLLECTION || list == self.sorted_list {
            return;
        }
        match (self.sorted_list, list) {
            (None, Some(_)) => {
                self.view_sort = (self.sort_column, self.ascending);
                (self.sort_column, self.ascending) = (columns::ORDER, true);
            }
            (Some(_), Some(_)) => (self.sort_column, self.ascending) = (columns::ORDER, true),
            (Some(_), None) => (self.sort_column, self.ascending) = self.view_sort,
            (None, None) => {}
        }
        self.sorted_list = list;
    }

    /// Lists the rows again, re-sorted, with the selected track still
    /// selected at its new place (the list then scrolls to it).
    pub(super) fn refresh_rows_keeping_current(&mut self) {
        let app = match self.app.upgrade() {
            Some(app) if self.shows_wanted() => return self.resort_wanted(&app),
            Some(app) if !self.shows_store_rows() => app,
            _ => return self.refresh_rows(),
        };
        let current = usize::try_from(app.get_current_track()).ok();
        // A collection track by its entry; any other row by its names.
        let names = |r: &TrackRow| (r.title.clone(), r.artist.clone(), r.album.clone());
        let was = current.and_then(|i| Some((*self.rows.get(i)?, self.list.row_data(i)?)));
        self.refresh_rows();
        let Some((local, row)) = was else {
            return;
        };
        let at = match local {
            Some(id) => self.rows.iter().position(|r| *r == Some(id)),
            None => (0..self.list.row_count()).find(|&i| {
                self.rows[i].is_none()
                    && self
                        .list
                        .row_data(i)
                        .is_some_and(|r| names(&r) == names(&row))
            }),
        };
        app.set_current_track(at.map_or(-1, |i| i as i32));
    }
}
