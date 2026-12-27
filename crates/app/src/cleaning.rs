//! Choosing what to clean, asking, moving it to the Recycle Bin, and saying
//! what happened. The rules for all of it are in `docs/specs/05-xoa-an-toan.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime};

use diskusage_core::cleanup::{
    self, Advice, Item, Kept, Level, Moved, Protection, RecycleError, Suggestion,
};
use diskusage_core::pace::Pace;
use diskusage_core::platform::{self, KnownFolders};
use diskusage_core::tree::{Node, NodeKind};
use gpui_kit::{AppContext, Context, FocusHandle, ScrollStrategy, UniformListScrollHandle, Window};

use crate::app::{DiskUsage, FRAME, Place, Screen, present_volume};
use crate::emptying::Emptying;
use crate::model;

/// The four folders of the cleanup screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Safe,
    Rebuildable,
    Review,
    Kept,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Safe, Self::Rebuildable, Self::Review, Self::Kept];

    pub fn level(self) -> Option<Level> {
        match self {
            Self::Safe => Some(Level::Safe),
            Self::Rebuildable => Some(Level::Rebuildable),
            Self::Review => Some(Level::Review),
            Self::Kept => None,
        }
    }
}

#[derive(Default)]
pub struct Clean {
    pub tab: Tab,
    /// The row the arrow keys move.
    pub cursor: Option<usize>,
    pub scroll: UniformListScrollHandle,
}

/// What a scanned place offers, and what the user ticked.
#[derive(Default)]
pub struct Offers {
    pub advice: Option<Advice>,
    pub picked: BTreeSet<Vec<String>>,
    /// Moved while the advice was still being worked out.
    moved: Vec<(Vec<String>, u64)>,
    /// Tells advice about an older tree from the current one.
    revision: u64,
    /// When the work on `advice` began.
    pub since: Option<Instant>,
}

/// One thing the user wants in the Recycle Bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub title: String,
    /// `None` for something chosen freely while browsing.
    pub level: Option<Level>,
    pub names: Vec<String>,
    pub command: Option<&'static str>,
    pub item: Item,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Finding out what would stay behind.
    Checking,
    /// Waiting for a yes.
    Ready,
    /// Waiting for a yes to deleting all `wanted` for good.
    AskErase,
    /// This many are done with.
    Moving(usize),
    Done,
    /// Another matter: nothing is `wanted` then.
    Emptying(Emptying),
}

pub struct Dialog {
    /// Of the place everything in here belongs to.
    pub root: String,
    pub stage: Stage,
    pub wanted: Vec<Wanted>,
    /// Which of `wanted` stay where they are, and why.
    pub kept: Vec<(usize, RecycleError)>,
    /// Which of `wanted` went only in part.
    pub partly: Vec<(usize, Moved)>,
    /// Deleted for good instead of moved to the bin.
    pub erase: bool,
    /// Bytes moved of the one being worked on, or bytes gone from the bin.
    pub done: Arc<AtomicU64>,
    /// When the current stage began.
    pub since: Instant,
    pub pace: Pace,
    /// How long the moving took.
    pub took: Duration,
    /// Holds the focus while there is no button to.
    pub panel: FocusHandle,
    /// The harmless button.
    pub first: FocusHandle,
    pub(crate) number: u64,
}

impl Dialog {
    /// The user has to wait now. Also starts the clock.
    pub(crate) fn begin(&mut self, stage: Stage) {
        self.stage = stage;
        self.done = Arc::default();
        self.since = Instant::now();
        self.pace = Pace::default();
    }

    pub fn is_waiting(&self) -> bool {
        matches!(
            self.stage,
            Stage::Checking
                | Stage::Moving(_)
                | Stage::Emptying(Emptying::Looking | Emptying::Working(_))
        )
    }

    /// Bytes dealt with and bytes in all, where that can be told.
    pub fn amount(&self) -> Option<(u64, u64)> {
        let done = self.done.load(Relaxed);
        let (done, all) = match &self.stage {
            Stage::Moving(n) => {
                let sizes = || self.wanted.iter().map(|w| w.item.size);
                let current = sizes().nth(*n).unwrap_or(0);
                let before: u64 = sizes().take(*n).sum();
                (before + done.min(current), sizes().sum())
            }
            Stage::Emptying(Emptying::Working(before)) => (done.min(before.size), before.size),
            _ => return None,
        };
        (all > 0).then_some((done, all))
    }

    fn keep_pace(&mut self) {
        if let Some((done, all)) = self.amount() {
            self.pace
                .update(self.since.elapsed(), done as f64 / all as f64);
        }
    }

    /// What is not kept.
    pub fn moving(&self) -> impl Iterator<Item = &Wanted> {
        let kept = |i: &usize| self.kept.iter().any(|(k, _)| k == i);
        let all = self.wanted.iter().enumerate();
        all.filter(move |(i, _)| !kept(i)).map(|(_, w)| w)
    }

    /// Bytes that really went.
    pub fn moved_size(&self) -> u64 {
        let all: u64 = self.moving().map(|w| w.item.size).sum();
        self.partly.iter().fold(all, |sum, (i, moved)| {
            let planned = self.wanted.get(*i).map_or(0, |w| w.item.size);
            sum.saturating_sub(planned).saturating_add(moved.size)
        })
    }

    /// What was in use and may be free a moment later. The files of a cache
    /// that goes in pieces are held by the system: trying again is pointless.
    fn retryable(&self) -> impl Iterator<Item = &Wanted> {
        let kept = self.kept.iter();
        let in_use = kept.filter(|(_, e)| matches!(e, RecycleError::InUse(_)));
        in_use
            .filter_map(|(i, _)| self.wanted.get(*i))
            .filter(|w| !w.item.piecemeal)
    }

    /// What the Recycle Bin has no room for. Not what a command of its own
    /// cleans better.
    pub fn erasable(&self) -> Vec<&Wanted> {
        let kept = self.kept.iter();
        let no_room =
            kept.filter(|(_, e)| matches!(e, RecycleError::TooLarge | RecycleError::BinFull));
        no_room
            .filter_map(|(i, _)| self.wanted.get(*i))
            .filter(|w| w.command.is_none())
            .collect()
    }

    /// While some others can still be moved, those come first.
    pub fn offers_erasing(&self) -> bool {
        let ended = match self.stage {
            Stage::Ready => self.moving().next().is_none(),
            Stage::Done => true,
            _ => false,
        };
        ended && !self.erasable().is_empty()
    }

    pub fn can_retry(&self) -> bool {
        self.stage == Stage::Done && self.retryable().next().is_some()
    }
}

/// Whether the button is there, works, or says why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ability {
    Yes,
    No(String),
    /// This drive has no Recycle Bin.
    Hidden,
}

impl DiskUsage {
    // Advice

    /// Work out what can be cleaned in the background. `tree` is a copy of the
    /// one on screen.
    pub fn look_for_offers(&mut self, root: &str, tree: Node, cx: &mut Context<Self>) {
        let Some(place) = self.places.iter_mut().find(|p| p.root == root) else {
            return;
        };
        let revision = place.offers.revision + 1;
        place.offers = Offers {
            revision,
            since: Some(Instant::now()),
            ..Offers::default()
        };
        self.keep_time(cx);
        let Some(folders) = self.folders.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let root = root.to_owned();
        let place_root = root.clone();
        let env = self.env;
        let work = cx.background_spawn(async move {
            let guard = Arc::new(Protection::new(&folders, &data_dir));
            cleanup::advise(guard, &folders, &env, &root, &tree, SystemTime::now())
        });
        cx.spawn(async move |this, cx| {
            let mut advice = work.await;
            this.update(cx, |this, cx| {
                let Some(place) = this.places.iter_mut().find(|p| p.root == place_root) else {
                    return;
                };
                let offers = &mut place.offers;
                if offers.revision != revision {
                    return;
                }
                for (names, size) in offers.moved.drain(..) {
                    advice.forget(&names, size);
                }
                let safe = advice.suggestions.iter().filter(|s| s.level == Level::Safe);
                offers.picked = safe.map(|s| s.names.clone()).collect();
                offers.advice = Some(advice);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // The cleanup screen

    /// The rows of the open folder on the cleanup screen that can be ticked.
    pub fn offered(&self) -> Vec<&Suggestion> {
        let advice = self.place().and_then(|p| p.offers.advice.as_ref());
        let level = self.clean.tab.level();
        let all = advice.into_iter().flat_map(|a| &a.suggestions);
        all.filter(|s| Some(s.level) == level).collect()
    }

    pub fn kept(&self) -> &[Kept] {
        let advice = self.place().and_then(|p| p.offers.advice.as_ref());
        advice.map_or(&[], |a| &a.kept)
    }

    fn row_count(&self) -> usize {
        match self.clean.tab {
            Tab::Kept => self.kept().len(),
            _ => self.offered().len(),
        }
    }

    pub fn open_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.clean = Clean {
            tab,
            ..Clean::default()
        };
        cx.notify();
    }

    pub fn move_tick(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.row_count().checked_sub(1) else {
            return;
        };
        let row = match self.clean.cursor {
            Some(row) => row.saturating_add_signed(by).min(last),
            None => 0,
        };
        self.clean.cursor = Some(row);
        self.clean
            .scroll
            .scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub fn toggle_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.clean.cursor = Some(row);
        let names = self.offered().get(row).map(|s| s.names.clone());
        if let Some(names) = names
            && let Some(place) = self.places.get_mut(self.current)
            && !place.offers.picked.remove(&names)
        {
            place.offers.picked.insert(names);
        }
        cx.notify();
    }

    pub fn all_ticked(&self) -> bool {
        let Some(place) = self.place() else {
            return false;
        };
        let mut rows = self.offered().into_iter();
        rows.all(|s| place.offers.picked.contains(&s.names))
    }

    /// Tick the whole open folder, or untick it when it all is.
    pub fn toggle_all(&mut self, cx: &mut Context<Self>) {
        let on = !self.all_ticked();
        let names: Vec<_> = self.offered().iter().map(|s| s.names.clone()).collect();
        if let Some(place) = self.places.get_mut(self.current) {
            for names in names {
                if on {
                    place.offers.picked.insert(names);
                } else {
                    place.offers.picked.remove(&names);
                }
            }
        }
        cx.notify();
    }

    /// Everything ticked, on all of the folders.
    pub fn ticked(&self) -> Vec<&Suggestion> {
        let Some(place) = self.place() else {
            return Vec::new();
        };
        let all = place.offers.advice.iter().flat_map(|a| &a.suggestions);
        all.filter(|s| place.offers.picked.contains(&s.names))
            .collect()
    }

    pub fn ask_for_ticked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.place().is_some_and(Place::can_clean) {
            return;
        }
        let wanted = self.ticked().into_iter().map(|s| Wanted {
            title: s.title.clone(),
            level: Some(s.level),
            names: s.names.clone(),
            command: s.command,
            item: s.item.clone(),
        });
        let wanted = wanted.collect();
        self.ask(wanted, window, cx);
    }

    // Browsing

    pub fn can_recycle_selected(&self) -> Ability {
        let Some(place) = self.place() else {
            return Ability::Hidden;
        };
        if !place.has_bin || self.folders.is_none() {
            return Ability::Hidden;
        }
        if !place.live {
            return Ability::No("Quét lại trước khi chuyển vào Thùng rác".into());
        }
        let nodes = self.selected_nodes();
        if nodes.is_empty() {
            return Ability::No("Chưa chọn mục nào".into());
        }
        for node in nodes {
            let mut names = self.browse.path.clone();
            names.push(node.name.clone());
            let advice = place.offers.advice.as_ref();
            if let Some(shield) = advice.and_then(|a| a.shield(&names)) {
                return Ability::No(format!("{}: {shield}, được bảo vệ", node.name));
            }
        }
        Ability::Yes
    }

    pub fn ask_for_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.can_recycle_selected() {
            Ability::Yes => {}
            // From the keyboard there is no button to look at.
            Ability::No(why) if !self.browse.selection.rows.is_empty() => {
                self.notice = Some(format!("{why}."));
                cx.notify();
                return;
            }
            _ => return,
        }
        let (Some(place), Some(folders)) = (self.place(), &self.folders) else {
            return;
        };
        let wanted = self.selected_nodes().into_iter().map(|node| {
            let mut names = self.browse.path.clone();
            names.push(node.name.clone());
            let path = PathBuf::from(model::full_path(&place.root, &names));
            let advice = place.offers.advice.as_ref();
            let suggestion = advice.and_then(|a| a.suggestion(&names));
            Wanted {
                title: node.name.clone(),
                level: suggestion.map(|s| s.level),
                command: None,
                item: Item {
                    is_dir: node.kind == NodeKind::Dir,
                    size: node.size,
                    temp: cleanup::is_in_temp(folders, &path),
                    piecemeal: suggestion.is_some_and(|s| s.item.piecemeal),
                    path,
                },
                names,
            }
        });
        let wanted = wanted.collect();
        self.ask(wanted, window, cx);
    }

    // The dialog

    /// Open the confirmation and look, item by item, at what would stay behind.
    fn ask(&mut self, wanted: Vec<Wanted>, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.place().map(|p| p.root.clone());
        let (Some(root), Some(folders)) = (root, self.folders.clone()) else {
            return;
        };
        if wanted.is_empty() || self.dialog.is_some() {
            return;
        }
        let items: Vec<Item> = wanted.iter().map(|w| w.item.clone()).collect();
        let number = self.open_dialog(root, Stage::Checking, wanted, window, cx);
        let data_dir = self.data_dir.clone();
        cx.spawn(async move |this, cx| {
            let guard = guard(folders, data_dir, cx).await;
            let mut before = 0;
            for (i, item) in items.into_iter().enumerate() {
                let (guard, size) = (guard.clone(), item.size);
                let work = cx.background_spawn(async move {
                    cleanup::check(&guard, &item, before, SystemTime::now())
                });
                let result = work.await;
                if result.is_ok() {
                    before += size;
                }
                let still_open = this.update(cx, |this, cx| {
                    let Some(dialog) = this.dialog_numbered(number) else {
                        return false;
                    };
                    if let Err(e) = result {
                        dialog.kept.push((i, e));
                    }
                    if i + 1 == dialog.wanted.len() {
                        dialog.stage = Stage::Ready;
                    }
                    cx.notify();
                    true
                });
                if !still_open.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Returns its number.
    pub(crate) fn open_dialog(
        &mut self,
        root: String,
        stage: Stage,
        wanted: Vec<Wanted>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.dialogs += 1;
        let dialog = Dialog {
            root,
            stage,
            wanted,
            kept: Vec::new(),
            partly: Vec::new(),
            done: Arc::default(),
            since: Instant::now(),
            pace: Pace::default(),
            erase: false,
            took: Duration::ZERO,
            panel: cx.focus_handle(),
            first: cx.focus_handle().tab_stop(true),
            number: self.dialogs,
        };
        window.focus(&dialog.first, cx);
        self.dialog = Some(dialog);
        self.keep_time(cx);
        cx.notify();
        self.dialogs
    }

    pub(crate) fn dialog_numbered(&mut self, number: u64) -> Option<&mut Dialog> {
        self.dialog.as_mut().filter(|d| d.number == number)
    }

    /// The red button.
    pub fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &self.dialog else {
            return;
        };
        if dialog.stage == Stage::Ready {
            let wanted = dialog.moving().cloned().collect();
            self.start_moving(wanted, window, cx);
        }
    }

    /// Ask once more, about deleting what the bin has no room for.
    pub fn ask_to_erase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.as_mut().filter(|d| d.offers_erasing()) else {
            return;
        };
        dialog.wanted = dialog.erasable().into_iter().cloned().collect();
        dialog.kept.clear();
        dialog.partly.clear();
        dialog.stage = Stage::AskErase;
        // The harmless button, so that a second Enter does nothing bad.
        let first = dialog.first.clone();
        window.focus(&first, cx);
        cx.notify();
    }

    /// The red button of that question. The only way to `cleanup::erase`.
    pub fn confirm_erase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        if dialog.stage == Stage::AskErase {
            dialog.erase = true;
            let wanted = dialog.wanted.clone();
            self.start_moving(wanted, window, cx);
        }
    }

    /// Only what was in use: the rest would fail the same way.
    pub fn retry_moving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.as_ref().filter(|d| d.can_retry()) else {
            return;
        };
        let wanted = dialog.retryable().cloned().collect();
        self.start_moving(wanted, window, cx);
    }

    fn start_moving(&mut self, wanted: Vec<Wanted>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folders) = self.folders.clone() else {
            return;
        };
        let Some(dialog) = self.dialog.as_mut().filter(|_| !wanted.is_empty()) else {
            return;
        };
        dialog.begin(Stage::Moving(0));
        dialog.kept.clear();
        dialog.partly.clear();
        dialog.wanted = wanted.clone();
        window.focus(&dialog.panel, cx);
        cx.notify();
        let (number, root) = (dialog.number, dialog.root.clone());
        let act = if dialog.erase {
            cleanup::erase
        } else {
            cleanup::recycle
        };
        self.keep_time(cx);
        let data_dir = self.data_dir.clone();
        cx.spawn_in(window, async move |this, cx| {
            let guard = guard(folders, data_dir, cx).await;
            for (i, wanted) in wanted.into_iter().enumerate() {
                let (guard, item) = (guard.clone(), wanted.item.clone());
                let done = Arc::new(AtomicU64::new(0));
                let shown = done.clone();
                this.update(cx, |this, _| {
                    if let Some(dialog) = this.dialog_numbered(number) {
                        dialog.done = shown;
                    }
                })
                .ok();
                let work = cx.background_spawn(async move {
                    // A thread of its own: COM's settings stay with a thread.
                    let mover =
                        std::thread::spawn(move || act(&guard, &item, SystemTime::now(), &done));
                    let crashed = |_| Err(RecycleError::Other("Lỗi bên trong app".into()));
                    mover.join().unwrap_or_else(crashed)
                });
                let result = work.await;
                this.update(cx, |this, cx| {
                    if let Ok(moved) = &result {
                        // The folder of a cache stays, even when it is empty.
                        let stays = wanted.item.piecemeal || moved.left_files > 0;
                        let stays = stays.then_some(*moved);
                        this.take_out(&root, &wanted.names, stays);
                    }
                    if let Some(dialog) = this.dialog_numbered(number) {
                        dialog.stage = Stage::Moving(i + 1);
                        dialog.done = Arc::default();
                        match result {
                            Err(e) => dialog.kept.push((i, e)),
                            Ok(moved) if moved.left_files > 0 => dialog.partly.push((i, moved)),
                            Ok(_) => {}
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
            let place = root.clone();
            let volume = cx.background_spawn(async move { present_volume(&place) });
            let volume = volume.await;
            this.update_in(cx, |this, window, cx| {
                if let Some(place) = this.places.iter_mut().find(|p| p.root == root) {
                    place.set_volume(volume);
                }
                if let Some(dialog) = this.dialog_numbered(number) {
                    dialog.took = dialog.since.elapsed();
                    dialog.stage = Stage::Done;
                    let first = dialog.first.clone();
                    window.focus(&first, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Whether something on screen shows how long it has been going on. Scans
    /// have a clock of their own.
    fn shows_time(&self) -> bool {
        self.dialog.as_ref().is_some_and(Dialog::is_waiting)
            || (self.screen == Screen::Clean
                && self
                    .place()
                    .is_some_and(|p| p.offers.advice.is_none() && p.offers.since.is_some()))
    }

    /// Keep the clocks and progress bars going for as long as there are any.
    /// Call it whenever a wait may have begun.
    pub(crate) fn keep_time(&mut self, cx: &mut Context<Self>) {
        if self.keeps_time {
            return;
        }
        self.keeps_time = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let goes_on = this.update(cx, |this, cx| {
                    this.keeps_time = this.shows_time();
                    if this.keeps_time {
                        if let Some(dialog) = &mut this.dialog {
                            dialog.keep_pace();
                        }
                        cx.notify();
                    }
                    this.keeps_time
                });
                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Something is in the Recycle Bin or deleted now: take it off every screen. `stays`
    /// for a folder that is still there, with less in it.
    fn take_out(&mut self, root: &str, names: &[String], stays: Option<Moved>) {
        let current = self.place().is_some_and(|p| p.root == root);
        let Some(place) = self.places.iter_mut().find(|p| p.root == root) else {
            return;
        };
        let Some(tree) = place.overview.as_mut().map(|o| &mut o.tree) else {
            return;
        };
        let mut gone = names.to_vec();
        let less = match stays {
            None => tree.remove(names).map(|removed| removed.size),
            Some(moved) => {
                // Not the folder is gone but something in it.
                gone.push(String::new());
                tree.thin_out(names, moved.left_files, moved.left)
            }
        };
        let Some(less) = less else {
            return;
        };
        let offers = &mut place.offers;
        match &mut offers.advice {
            Some(advice) => advice.forget(&gone, less),
            None => offers.moved.push((gone, less)),
        }
        offers.picked.retain(|picked| !picked.starts_with(names));
        if current {
            self.browse.selection.clear();
            self.clean.cursor = None;
            self.climb_to_existing();
        }
    }

    pub fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = |d: &Dialog| {
            matches!(
                d.stage,
                Stage::Moving(_) | Stage::Emptying(Emptying::Working(_))
            )
        };
        if self.dialog.as_ref().is_some_and(busy) {
            return;
        }
        self.dialog = None;
        self.go(self.screen, window, cx);
    }

    /// Tab, held inside the dialog.
    pub fn step_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.dialog.as_ref().map(|d| d.panel.clone()) else {
            return;
        };
        // More than there can be buttons behind the dialog.
        for _ in 0..1000 {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
            if panel.contains_focused(window, cx) {
                return;
            }
        }
        window.focus(&panel, cx);
    }

    pub fn show_recycle_bin(&mut self, cx: &mut Context<Self>) {
        let work = cx.background_spawn(async move {
            let shown = std::thread::spawn(platform::open_recycle_bin);
            shown.join().is_ok_and(|result| result.is_ok())
        });
        cx.spawn(async move |this, cx| {
            if !work.await {
                this.update(cx, |this, cx| {
                    this.notice = Some("Không mở được Thùng rác. Hãy mở từ màn hình nền.".into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub fn open_cleanup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Screen::Clean, window, cx);
    }
}

async fn guard<C: AppContext>(
    folders: Arc<KnownFolders>,
    data_dir: PathBuf,
    cx: &C,
) -> Arc<Protection> {
    let build = move || Arc::new(Protection::new(&folders, &data_dir));
    cx.background_spawn(async move { build() }).await
}

/// "ổ C:", for sentences.
pub fn drive_of(root: &str) -> String {
    match Path::new(root).components().next() {
        Some(std::path::Component::Prefix(prefix))
            if matches!(prefix.kind(), std::path::Prefix::Disk(_)) =>
        {
            format!("ổ {}", prefix.as_os_str().to_string_lossy())
        }
        _ => "ổ này".into(),
    }
}

impl Place {
    /// Ready to be cleaned: a complete, fresh tree on a drive with a bin.
    pub fn can_clean(&self) -> bool {
        self.live && self.has_bin
    }
}
