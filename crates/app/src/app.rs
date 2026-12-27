//! The state behind every screen, and what the user can do to it. Drawing is in
//! the screen modules.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use diskusage_core::cleanup;
use diskusage_core::history::Since;
use diskusage_core::job::{self, JobError};
use diskusage_core::overview::{self, Comparison, Overview};
use diskusage_core::pace::Pace;
use diskusage_core::platform::{self, BinContents, KnownFolders, Volume};
use diskusage_core::scan::{Finished, Progress, Scan, ScanError};
use diskusage_core::settings::{self, Schedule, Settings, WindowPlace};
use diskusage_core::store::{Snapshot, Store, Trigger};
use diskusage_core::tree::{Node, NodeKind};
use gpui_kit::{
    AppContext, ClipboardItem, Context, FocusHandle, PathPromptOptions, ScrollStrategy,
    Subscription, UniformListScrollHandle, Window, WindowBounds, actions,
};

use crate::cleaning::{Clean, Dialog, Offers, Tab};
use crate::emptying::Bin;
use crate::model::{self, Offer};
use crate::schedule::{self, Plan};
use crate::selection::Selection;
use crate::theme;

actions!(
    disk_usage,
    [
        Quit,
        StartScan,
        GoDrive,
        GoBrowse,
        GoChanges,
        GoClean,
        FolderUp,
        OpenRow,
        SelectAll,
        Dismiss,
        RowUp,
        RowDown,
        RowUpExtend,
        RowDownExtend,
        RowFirst,
        RowLast,
        ToggleRow,
        RecycleSelected,
        NextButton,
        PreviousButton,
    ]
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// First run, and "Thêm nơi quét" later.
    Pick,
    Drive,
    Browse,
    Changes,
    Clean,
    Schedule,
    Scanning,
}

/// One entry of the side bar.
pub struct Place {
    pub root: String,
    /// `None` while its drive is away.
    pub volume: Option<Volume>,
    /// False when the user turned the Recycle Bin off, or there is none.
    pub has_bin: bool,
    pub overview: Option<Overview>,
    /// The tree is from a scan of this session: complete, and safe to act on.
    pub live: bool,
    pub loading: bool,
    pub offers: Offers,
}

impl Place {
    fn new(root: String) -> Self {
        Self {
            root,
            volume: None,
            has_bin: true,
            overview: None,
            live: false,
            loading: true,
            offers: Offers::default(),
        }
    }

    pub fn name(&self) -> String {
        model::place_name(&self.root, self.volume.as_ref())
    }

    pub fn is_drive(&self) -> bool {
        model::drive_letter(&self.root).is_some()
    }

    pub fn set_volume(&mut self, present: Option<Present>) {
        self.has_bin = present.as_ref().is_none_or(|p| p.has_bin);
        self.volume = present.map(|p| p.volume);
    }
}

pub struct RunningScan {
    pub root: String,
    pub progress: Arc<Progress>,
    pub started: Instant,
    /// Total bytes the percentage is measured against.
    pub expected: u64,
    /// `expected` is only an upper limit, so time cannot be told from it.
    pub first_time: bool,
    pub pace: Pace,
    pub cards: VecDeque<Card>,
    /// Cards shown so far; also picks the colour of the next one.
    pub card_count: usize,
    next_card: Option<Finished>,
}

/// A finished folder sliding by.
pub struct Card {
    pub name: String,
    pub number: usize,
    pub since: Instant,
}

pub const CARDS: usize = 5;
const CARD_EVERY: Duration = Duration::from_millis(450);
pub(crate) const FRAME: Duration = Duration::from_millis(33);

#[derive(Default)]
pub struct Browse {
    /// Folder names from the place down to the open folder.
    pub path: Vec<String>,
    pub selection: Selection,
    pub scroll: UniformListScrollHandle,
}

#[derive(Default)]
pub struct Picker {
    pub offers: Option<Vec<Offer>>,
}

/// Makes the task of Windows match a schedule. Slow.
pub type Registrar = Arc<dyn Fn(&Schedule) -> anyhow::Result<()> + Send + Sync>;

pub struct DiskUsage {
    pub(crate) data_dir: PathBuf,
    /// `None` when Windows would not say; then nothing can be cleaned.
    pub folders: Option<Arc<KnownFolders>>,
    /// Tells Windows about a schedule. `None` when that cannot work.
    pub(crate) scheduler: Option<Registrar>,
    /// How to read environment variables.
    pub(crate) env: fn(&str) -> Option<OsString>,
    pub settings: Settings,
    /// False when the file could not be read; then it is never written either.
    can_save: bool,
    pub places: Vec<Place>,
    pub current: usize,
    pub screen: Screen,
    /// Where to return when the scan or the picker is left.
    back: Screen,
    pub notice: Option<String>,
    pub scan: Option<RunningScan>,
    /// The place whose scan failed, and why.
    pub failed: Option<(String, String)>,
    queue: VecDeque<String>,
    pub picker: Picker,
    pub browse: Browse,
    pub clean: Clean,
    pub plan: Plan,
    pub dialog: Option<Dialog>,
    /// See [`DiskUsage::keep_time`].
    pub(crate) keeps_time: bool,
    pub(crate) bin: Bin,
    /// What the Recycle Bins held when last looked at.
    pub in_bin: Option<BinContents>,
    /// How many dialogs there have been.
    pub(crate) dialogs: u64,
    /// What would have been opened in Explorer.
    #[cfg(test)]
    pub opened: Vec<PathBuf>,
    pub since: Since,
    pub animate: bool,
    pub focus: FocusHandle,
    pub list_focus: FocusHandle,
    _appearance: Subscription,
}

enum Outcome {
    /// With a copy of the tree to look for things to clean in.
    Done(Box<Overview>, Node, Option<String>),
    Cancelled,
    Failed(String),
}

impl DiskUsage {
    pub fn new(
        data_dir: PathBuf,
        folders: Option<KnownFolders>,
        scheduler: Option<Registrar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (settings, notice, can_save) = match settings::load(&data_dir) {
            Ok(loaded) if loaded.was_damaged => (
                loaded.settings,
                Some(
                    "File cài đặt bị hỏng nên app dùng cài đặt mặc định. Bản hỏng được giữ lại với tên settings.bad.json."
                        .to_owned(),
                ),
                true,
            ),
            Ok(loaded) => (loaded.settings, None, true),
            Err(e) => (
                Settings::default(),
                Some(format!("{e:#}. Thay đổi trong phiên này sẽ không được lưu.")),
                false,
            ),
        };
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            theme::follow_system(Some(window), cx);
            cx.notify();
        });
        let list_focus = cx.focus_handle().tab_stop(true);
        let mut this = Self {
            data_dir,
            folders: folders.map(Arc::new),
            scheduler,
            env: |name| std::env::var_os(name),
            can_save,
            places: settings.places.iter().cloned().map(Place::new).collect(),
            settings,
            current: 0,
            screen: Screen::Drive,
            back: Screen::Drive,
            notice,
            scan: None,
            failed: None,
            queue: VecDeque::new(),
            picker: Picker::default(),
            browse: Browse::default(),
            clean: Clean::default(),
            plan: Plan::default(),
            dialog: None,
            keeps_time: false,
            bin: Bin::REAL,
            in_bin: None,
            dialogs: 0,
            #[cfg(test)]
            opened: Vec::new(),
            since: Since::Week,
            animate: platform::animations_enabled(),
            focus: cx.focus_handle(),
            list_focus,
            _appearance: appearance,
        };
        if this.places.is_empty() {
            this.open_picker(window, cx);
        }
        for i in 0..this.places.len() {
            this.load_place(this.places[i].root.clone(), cx);
        }
        this.sync_schedule(cx);
        window.focus(&this.focus, cx);
        // "2 giờ trước" would otherwise go stale in an idle window.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        this
    }

    // Places

    pub fn place(&self) -> Option<&Place> {
        self.places.get(self.current)
    }

    pub fn comparison(&self, since: Since) -> Option<&Comparison> {
        let index = Since::ALL.iter().position(|&s| s == since)?;
        self.place()?.overview.as_ref()?.comparisons[index].as_ref()
    }

    pub fn select_place(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = index;
        self.browse = Browse::default();
        self.clean = Clean::default();
        let screen = match self.screen {
            Screen::Pick | Screen::Scanning => Screen::Drive,
            other => other,
        };
        self.go(screen, window, cx);
    }

    /// Read the drive and the history of one place in the background.
    fn load_place(&mut self, root: String, cx: &mut Context<Self>) {
        let data_dir = self.data_dir.clone();
        let wanted = root.clone();
        let work = cx.background_spawn(async move {
            let volume = present_volume(&wanted);
            let overview = Store::open(&data_dir).and_then(|store| overview::load(&store, &wanted));
            let copy = overview
                .as_ref()
                .ok()
                .and_then(|o| Some(o.as_ref()?.tree.clone()));
            (volume, overview, copy)
        });
        cx.spawn(async move |this, cx| {
            let (volume, overview, copy) = work.await;
            this.update(cx, |this, cx| {
                let Some(place) = this.places.iter_mut().find(|p| p.root == root) else {
                    return;
                };
                place.set_volume(volume);
                place.loading = false;
                match overview {
                    // A scan that ended meanwhile knows better.
                    Ok(overview) if !place.live => {
                        place.overview = overview;
                        if let Some(copy) = copy {
                            this.look_for_offers(&root, copy, cx);
                        }
                    }
                    Ok(_) => {}
                    Err(e) => this.notice = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // The schedule

    /// The app may have been moved, or the task removed by hand.
    fn sync_schedule(&mut self, cx: &mut Context<Self>) {
        let Some(scheduler) = self.scheduler.clone().filter(|_| self.can_save) else {
            return;
        };
        let schedule = self.settings.schedule.clone();
        let work = cx.background_spawn(async move { scheduler(&schedule) });
        cx.spawn(async move |this, cx| {
            let Err(e) = work.await else {
                return;
            };
            this.update(cx, |this, cx| {
                // Without a schedule nobody misses anything.
                if this.settings.schedule.is_on() {
                    this.notice = Some(format!("Lịch tự quét có thể không chạy. {e:#}"));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn open_schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.plan = Plan {
            draft: self.settings.schedule.clone(),
            last: std::mem::take(&mut self.plan.last),
            ..Plan::default()
        };
        let roots: Vec<String> = self.places.iter().map(|p| p.root.clone()).collect();
        let data_dir = self.data_dir.clone();
        let work = cx.background_spawn(async move {
            let store = Store::open(&data_dir).ok()?;
            let last = roots.into_iter().filter_map(|root| {
                let all = store.snapshots(&root).ok()?;
                let last = all.iter().find(|s| s.trigger == Trigger::Schedule)?;
                Some((root, last.finished_at))
            });
            Some(last.collect::<Vec<_>>())
        });
        cx.spawn(async move |this, cx| {
            if let Some(last) = work.await {
                this.update(cx, |this, cx| {
                    this.plan.last = last;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        self.go(Screen::Schedule, window, cx);
    }

    fn change_plan(&mut self, change: impl FnOnce(&mut Schedule), cx: &mut Context<Self>) {
        if !self.plan.saving {
            change(&mut self.plan.draft);
            self.plan.error = None;
            cx.notify();
        }
    }

    pub fn toggle_schedule(&mut self, cx: &mut Context<Self>) {
        let place = self.place().map(|p| p.root.clone());
        self.change_plan(
            |draft| {
                draft.enabled = !draft.enabled;
                // Something sensible to start from.
                if draft.enabled && draft.hours.is_empty() && draft.places.is_empty() {
                    draft.hours = vec![9, 21];
                    draft.places.extend(place);
                }
            },
            cx,
        );
    }

    pub fn toggle_hour(&mut self, hour: u8, cx: &mut Context<Self>) {
        self.change_plan(
            |draft| match draft.hours.binary_search(&hour) {
                Ok(at) => {
                    draft.hours.remove(at);
                }
                Err(at) => draft.hours.insert(at, hour),
            },
            cx,
        );
    }

    pub fn toggle_auto(&mut self, root: &str, cx: &mut Context<Self>) {
        self.change_plan(
            |draft| {
                let before = draft.places.len();
                draft.places.retain(|place| place != root);
                if draft.places.len() == before {
                    draft.places.push(root.to_owned());
                }
            },
            cx,
        );
    }

    pub fn toggle_battery(&mut self, cx: &mut Context<Self>) {
        self.change_plan(|draft| draft.skip_on_battery = !draft.skip_on_battery, cx);
    }

    pub fn schedule_changed(&self) -> bool {
        self.plan.draft != self.settings.schedule
    }

    pub fn can_save_schedule(&self) -> bool {
        self.schedule_changed()
            && !self.plan.saving
            && schedule::missing(&self.plan.draft).is_none()
    }

    pub fn save_schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_save_schedule() {
            return;
        }
        let Some(scheduler) = self.scheduler.clone().filter(|_| self.can_save) else {
            self.plan.error = Some("Không lưu được cài đặt trong phiên này.".into());
            cx.notify();
            return;
        };
        self.plan.saving = true;
        self.plan.error = None;
        // The button goes dull and takes no more keys.
        window.focus(&self.focus, cx);
        cx.notify();
        let schedule = self.plan.draft.clone();
        let wanted = schedule.clone();
        let work = cx.background_spawn(async move { scheduler(&wanted) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.plan.saving = false;
                let saved = result.and_then(|()| {
                    let settings = Settings {
                        schedule,
                        ..this.settings.clone()
                    };
                    settings::save(&this.data_dir, &settings)?;
                    this.settings = settings;
                    Ok(())
                });
                if let Err(e) = saved {
                    this.plan.error = Some(format!("Chưa lưu được. {e:#}"));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_settings(&mut self) {
        if !self.can_save {
            return;
        }
        if let Err(e) = settings::save(&self.data_dir, &self.settings) {
            self.notice = Some(format!("{e:#}"));
        }
    }

    pub fn remember_window(&mut self, window: &Window) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
        };
        let place = WindowPlace {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
            maximized,
        };
        if self.settings.window != Some(place) {
            self.settings.window = Some(place);
            self.save_settings();
        }
    }

    // Moving between screens

    pub fn go(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = screen;
        // The focused button may be gone; keys must keep working.
        let focus = match screen {
            Screen::Browse | Screen::Clean => &self.list_focus,
            _ => &self.focus,
        };
        window.focus(&focus.clone(), cx);
        if screen == Screen::Clean {
            self.look_in_bin(cx);
            self.keep_time(cx);
        }
        cx.notify();
    }

    /// For the shortcuts, which do nothing before there is a place to show.
    pub fn go_if_ready(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        if !self.places.is_empty() {
            self.go(screen, window, cx);
        }
    }

    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(self.back, window, cx);
    }

    fn remember_screen(&mut self) {
        if !matches!(self.screen, Screen::Pick | Screen::Scanning) {
            self.back = self.screen;
        }
    }

    // Choosing places

    pub fn open_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_screen();
        self.picker = Picker::default();
        let have: Vec<String> = self.places.iter().map(|p| p.root.clone()).collect();
        let profile = self.folders.as_ref().map(|f| f.profile.clone());
        let work = cx.background_spawn(async move {
            let profile = profile.ok_or(std::io::ErrorKind::NotFound)?;
            let profile = platform::canonical(&profile)?;
            let profile = platform::plain(&profile).to_string_lossy().into_owned();
            let volumes = platform::volumes();
            std::io::Result::Ok(model::offers(&profile, &volumes, &have, have.is_empty()))
        });
        cx.spawn(async move |this, cx| {
            let offers = work.await;
            this.update(cx, |this, cx| {
                match offers {
                    Ok(offers) => this.picker.offers = Some(offers),
                    Err(e) => {
                        this.picker.offers = Some(Vec::new());
                        this.notice = Some(format!("Không xem được các ổ đĩa: {e}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.go(Screen::Pick, window, cx);
    }

    pub fn toggle_offer(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(offer) = self.picker.offers.as_mut().and_then(|o| o.get_mut(index)) {
            offer.on = !offer.on;
            cx.notify();
        }
    }

    pub fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Chọn thư mục".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let roots = cx
                .background_spawn(async move {
                    paths
                        .iter()
                        .map(|path| {
                            let path = platform::canonical(path).ok()?;
                            platform::plain(&path).to_str().map(str::to_owned)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |this, cx| {
                for root in roots {
                    match root {
                        Some(root) => this.offer_folder(root),
                        None => {
                            this.notice = Some("Không mở được thư mục vừa chọn.".into());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn offer_folder(&mut self, root: String) {
        if self.places.iter().any(|p| p.root == root) {
            self.notice = Some(format!("{root} đã có trong danh sách."));
            return;
        }
        let offers = self.picker.offers.get_or_insert_default();
        if let Some(offer) = offers.iter_mut().find(|o| o.root == root) {
            offer.on = true;
            return;
        }
        offers.push(Offer {
            title: model::short_name(&root),
            detail: root.clone(),
            side: String::new(),
            on: true,
            root,
        });
    }

    pub fn has_choice(&self) -> bool {
        let offers = self.picker.offers.as_deref().unwrap_or_default();
        offers.iter().any(|o| o.on)
    }

    /// Add the chosen places and scan them one after another.
    pub fn accept_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen: Vec<String> = self
            .picker
            .offers
            .take()
            .into_iter()
            .flatten()
            .filter(|o| o.on)
            .map(|o| o.root)
            .collect();
        let Some(first) = chosen.first().cloned() else {
            return;
        };
        for root in &chosen {
            self.places.push(Place::new(root.clone()));
            self.settings.places.push(root.clone());
            self.load_place(root.clone(), cx);
        }
        self.save_settings();
        self.current = self
            .places
            .iter()
            .position(|p| p.root == first)
            .unwrap_or(0);
        self.browse = Browse::default();
        self.back = Screen::Drive;
        self.queue.extend(chosen);
        if self.scan.is_none() {
            self.next_in_queue(window, cx);
        }
        self.go(Screen::Scanning, window, cx);
    }

    // Scanning

    pub fn scan_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.place() else {
            return;
        };
        let root = place.root.clone();
        self.remember_screen();
        self.failed = None;
        match &self.scan {
            Some(running) if running.root != root => {
                if !self.queue.contains(&root) {
                    self.queue.push_back(root);
                }
            }
            Some(_) => {}
            None => self.start_scan(root, window, cx),
        }
        self.go(Screen::Scanning, window, cx);
    }

    /// Back to the running scan.
    pub fn show_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_screen();
        self.go(Screen::Scanning, window, cx);
    }

    /// Scan again what failed, whichever place is current by now.
    pub fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((root, _)) = self.failed.take() {
            self.start_scan(root, window, cx);
            cx.notify();
        }
    }

    fn next_in_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.queue.pop_front() {
            Some(root) => {
                self.start_scan(root, window, cx);
                true
            }
            None => false,
        }
    }

    fn start_scan(&mut self, root: String, window: &mut Window, cx: &mut Context<Self>) {
        let progress = Arc::new(Progress::default());
        let place = self.places.iter().find(|p| p.root == root);
        let before = place.and_then(|p| p.overview.as_ref());
        let expected = match before {
            Some(overview) => Some(overview.latest.total_bytes),
            None => place.and_then(|p| p.volume.as_ref()).map(Volume::used),
        };
        // All that is used on a drive is a good guess for the whole drive only.
        let first_time = before.is_none() && Path::new(&root).parent().is_some();
        self.scan = Some(RunningScan {
            root: root.clone(),
            progress: progress.clone(),
            started: Instant::now(),
            expected: expected.unwrap_or(0),
            first_time,
            pace: Pace::default(),
            cards: VecDeque::new(),
            card_count: 0,
            next_card: None,
        });
        let data_dir = self.data_dir.clone();
        let place = root.clone();
        let work = cx.background_spawn(async move {
            let outcome = scan_and_load(&data_dir, &place, &progress);
            (outcome, present_volume(&place))
        });
        cx.spawn_in(window, async move |this, cx| {
            let (outcome, volume) = work.await;
            this.update_in(cx, |this, window, cx| {
                this.scan_ended(root, outcome, volume, window, cx);
            })
            .ok();
        })
        .detach();
        self.tick(cx);
    }

    /// Redraw the scanning screen until the scan is over.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let Some(progress) = self.scan.as_ref().map(|s| Arc::downgrade(&s.progress)) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let goes_on = this.update(cx, |this, cx| {
                    // Another scan has its own loop.
                    let same = this
                        .scan
                        .as_ref()
                        .is_some_and(|s| Arc::downgrade(&s.progress).ptr_eq(&progress));
                    if same {
                        this.collect_cards();
                        // Everywhere else only the percentage is shown.
                        if this.scan_went_on() || this.screen == Screen::Scanning {
                            cx.notify();
                        }
                    }
                    same
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether there is another percentage to show.
    fn scan_went_on(&mut self) -> bool {
        let Some(scan) = &mut self.scan else {
            return false;
        };
        // Waiting for another scan says nothing about the speed of this one.
        if scan.expected == 0 || scan.progress.is_waiting() {
            return false;
        }
        let before = scan.pace.percent();
        let done = scan.progress.bytes.load(Relaxed) as f64 / scan.expected as f64;
        scan.pace.update(scan.started.elapsed(), done);
        scan.pace.percent() != before
    }

    fn collect_cards(&mut self) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        if scan.expected == 0
            && let Some(volume) = self
                .places
                .iter()
                .find(|p| p.root == scan.root)
                .and_then(|p| p.volume.as_ref())
        {
            scan.expected = volume.used();
        }
        // The largest since the last card says the most.
        for finished in scan.progress.take_finished() {
            if scan
                .next_card
                .as_ref()
                .is_none_or(|c| c.bytes <= finished.bytes)
            {
                scan.next_card = Some(finished);
            }
        }
        let due = scan
            .cards
            .back()
            .is_none_or(|c| c.since.elapsed() >= CARD_EVERY);
        if due && let Some(finished) = scan.next_card.take() {
            let name = finished.path.rsplit('/').next().unwrap_or_default();
            scan.cards.push_back(Card {
                name: name.to_owned(),
                number: scan.card_count,
                since: Instant::now(),
            });
            scan.card_count += 1;
            // One more than fits: it is on its way out.
            if scan.cards.len() > CARDS + 1 {
                scan.cards.pop_front();
            }
        }
    }

    pub fn stop_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.queue.clear();
        if let Some(scan) = self.scan.take() {
            scan.progress.cancel();
        }
        self.leave(window, cx);
    }

    fn scan_ended(
        &mut self,
        root: String,
        outcome: Outcome,
        volume: Option<Present>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Stopped, and perhaps started again since: that one reports itself.
        if matches!(outcome, Outcome::Cancelled) {
            return;
        }
        self.scan = None;
        let index = self.places.iter().position(|p| p.root == root);
        match outcome {
            Outcome::Done(overview, copy, warning) => {
                if let Some(index) = index {
                    let place = &mut self.places[index];
                    place.overview = Some(*overview);
                    if volume.is_some() {
                        place.set_volume(volume);
                    }
                    place.live = true;
                    place.loading = false;
                    if index == self.current {
                        self.browse.selection.clear();
                        self.clean.cursor = None;
                        self.climb_to_existing();
                    }
                }
                self.look_for_offers(&root, copy, cx);
                self.notice = warning.or(self.notice.take());
            }
            Outcome::Failed(reason) => {
                let more = !self.queue.is_empty();
                if self.screen == Screen::Scanning && !more {
                    self.failed = Some((root, reason));
                } else {
                    let name = model::short_name(&root);
                    self.notice = Some(format!("Không quét được {name}. {reason}"));
                }
            }
            Outcome::Cancelled => {}
        }
        let more = self.next_in_queue(window, cx);
        if self.screen == Screen::Scanning && self.failed.is_none() && !more {
            self.leave(window, cx);
        }
        cx.notify();
    }

    // Browsing

    pub fn folder(&self) -> Option<&Node> {
        self.place()?
            .overview
            .as_ref()?
            .tree
            .find(&self.browse.path)
    }

    /// The open folder may be gone after a scan; its nearest parent is not.
    pub(crate) fn climb_to_existing(&mut self) {
        while self.folder().is_none() && self.browse.path.pop().is_some() {}
    }

    pub fn can_select(&self, row: usize) -> bool {
        self.folder()
            .and_then(|f| f.children.get(row))
            .is_some_and(Node::has_exact_name)
    }

    pub fn open_folder(&mut self, path: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.browse.path = path;
        self.climb_to_existing();
        self.browse.selection.clear();
        self.browse.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.go(Screen::Browse, window, cx);
    }

    pub fn open_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(node) = self.folder().and_then(|f| f.children.get(row)) else {
            return;
        };
        if node.kind == NodeKind::Dir {
            let mut path = self.browse.path.clone();
            path.push(node.name.clone());
            self.open_folder(path, window, cx);
        }
    }

    pub fn folder_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut path = self.browse.path.clone();
        let Some(left) = path.pop() else {
            return;
        };
        self.open_folder(path, window, cx);
        // Land on the folder just left, as Explorer does.
        self.select_named(&left);
    }

    pub fn click_row(&mut self, row: usize, extend: bool, toggle: bool, cx: &mut Context<Self>) {
        let mut selection = std::mem::take(&mut self.browse.selection);
        if extend {
            selection.extend_to(row, |r| self.can_select(r));
        } else if !self.can_select(row) {
            selection.clear();
            selection.cursor = Some(row);
        } else if toggle {
            selection.toggle(row);
        } else {
            selection.only(row);
        }
        self.browse.selection = selection;
        cx.notify();
    }

    pub fn move_cursor(&mut self, by: isize, extend: bool, cx: &mut Context<Self>) {
        let count = self.folder().map_or(0, |f| f.children.len());
        if let Some(row) = self.browse.selection.step(by, count) {
            self.click_row(row, extend, false, cx);
            self.browse
                .scroll
                .scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let count = self.folder().map_or(0, |f| f.children.len());
        let mut selection = std::mem::take(&mut self.browse.selection);
        selection.all(count, |r| self.can_select(r));
        self.browse.selection = selection;
        cx.notify();
    }

    /// Esc: the topmost thing goes first.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.close_dialog(window, cx);
        } else if self.notice.is_some() {
            self.close_notice(window, cx);
        } else if self.screen == Screen::Pick {
            if !self.places.is_empty() {
                self.leave(window, cx);
            }
        } else if self.screen == Screen::Browse {
            self.clear_selection(window, cx);
        }
    }

    pub fn close_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        // The button that did this is gone with it.
        self.go(self.screen, window, cx);
    }

    pub fn clear_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browse.selection.clear();
        self.go(Screen::Browse, window, cx);
    }

    /// Open the folder holding `path` (with `/`) and select it there.
    pub fn show_in_browse(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut names: Vec<String> = path.split('/').map(str::to_owned).collect();
        let Some(last) = names.pop().filter(|name| !name.is_empty()) else {
            return self.open_folder(Vec::new(), window, cx);
        };
        self.open_folder(names, window, cx);
        self.select_named(&last);
    }

    /// From a row of the cleanup screen to the same thing in its folder.
    pub fn show_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let names = match self.clean.tab {
            Tab::Kept => self.kept().get(row).map(|k| k.names.join("/")),
            _ => self.offered().get(row).map(|s| s.names.join("/")),
        };
        if let Some(path) = names {
            self.show_in_browse(&path, window, cx);
        }
    }

    fn select_named(&mut self, name: &str) {
        let row = self
            .folder()
            .and_then(|f| f.children.iter().position(|c| c.name == name));
        if let Some(row) = row
            && self.can_select(row)
        {
            self.browse.selection.only(row);
            self.browse
                .scroll
                .scroll_to_item(row, ScrollStrategy::Center);
        }
    }

    pub fn selected_nodes(&self) -> Vec<&Node> {
        let children = self.folder().map_or(&[][..], |f| &f.children);
        let rows = self.browse.selection.rows.iter();
        rows.filter_map(|&row| children.get(row)).collect()
    }

    /// Full paths of the selected rows, or of the open folder when none is.
    fn selected_paths(&self) -> Vec<PathBuf> {
        let Some(place) = self.place() else {
            return Vec::new();
        };
        let folder = model::full_path(&place.root, &self.browse.path);
        let mut paths: Vec<PathBuf> = self
            .selected_nodes()
            .iter()
            .map(|node| PathBuf::from(model::full_path(&folder, &[&node.name])))
            .collect();
        if paths.is_empty() {
            paths.push(folder.into());
        }
        paths
    }

    pub fn copy_paths(&mut self, cx: &mut Context<Self>) {
        let text: Vec<String> = self
            .selected_paths()
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(text.join("\r\n")));
    }

    pub fn reveal_selected(&mut self, cx: &mut Context<Self>) {
        self.reveal(self.selected_paths(), cx);
    }

    /// Show paths that share one parent folder in Explorer.
    pub fn reveal(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.in_explorer(move || select(&paths), cx);
    }

    /// Go into a folder in Explorer. A file is shown where it lies.
    pub fn open_in_explorer(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Tests should not leave windows behind.
        #[cfg(test)]
        {
            self.opened.push(path);
            cx.notify();
        }
        #[cfg(not(test))]
        self.in_explorer(
            move || {
                if path.is_dir() {
                    platform::open_folder(&path).ok()
                } else {
                    select(&[path])
                }
            },
            cx,
        );
    }

    fn in_explorer(
        &mut self,
        show: impl FnOnce() -> Option<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let work = cx.background_spawn(async move {
            // A thread of its own: COM's settings stay with a thread.
            std::thread::spawn(show).join().ok().flatten()
        });
        cx.spawn(async move |this, cx| {
            if work.await.is_some() {
                return;
            }
            this.update(cx, |this, cx| {
                this.notice = Some(
                    "Không mở được trong Explorer. Mục này có thể đã bị xoá hoặc dời chỗ, hãy quét lại."
                        .into(),
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn select(paths: &[PathBuf]) -> Option<()> {
    let first = paths.first()?;
    match first.parent() {
        Some(folder) => platform::reveal(folder, paths).ok(),
        // A drive has no parent to select it in.
        None => platform::reveal(first, &[] as &[PathBuf]).ok(),
    }
}

impl Drop for DiskUsage {
    fn drop(&mut self) {
        if let Some(scan) = &self.scan {
            scan.progress.cancel();
        }
    }
}

/// The drive of a place that is there now.
pub struct Present {
    volume: Volume,
    has_bin: bool,
}

/// `None` when the drive or the folder is not there now.
pub fn present_volume(root: &str) -> Option<Present> {
    let root = Path::new(root);
    std::fs::metadata(root).ok()?;
    let volume = platform::volume_of(root).ok()?;
    Some(Present {
        has_bin: cleanup::has_recycle_bin(&volume),
        volume,
    })
}

fn scan_and_load(data_dir: &Path, root: &str, progress: &Progress) -> Outcome {
    let (scan, warning) = match job::run(data_dir, Path::new(root), Trigger::Manual, true, progress)
    {
        Ok((scan, _)) => (scan, None),
        Err(JobError::Scan(ScanError::Cancelled)) => return Outcome::Cancelled,
        Err(JobError::Save(scan, e)) => {
            let warning = format!("Đã quét xong nhưng không lưu được vào lịch sử: {e:#}");
            (*scan, Some(warning))
        }
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    let saved = Store::open(data_dir).and_then(|store| overview::load(&store, root));
    let overview = match saved {
        Ok(Some(overview)) if warning.is_none() => Overview {
            tree: scan.tree,
            ..overview
        },
        _ => unsaved(scan, progress),
    };
    let copy = overview.tree.clone();
    Outcome::Done(Box::new(overview), copy, warning)
}

/// A scan the history does not have can still be shown.
fn unsaved(scan: Scan, progress: &Progress) -> Overview {
    let unix = |t: SystemTime| {
        t.duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    };
    Overview {
        latest: Snapshot {
            id: 0,
            root: scan.root.to_string_lossy().into_owned(),
            started_at: unix(scan.started),
            finished_at: unix(scan.finished),
            total_bytes: scan.tree.size,
            file_count: scan.tree.files,
            error_count: progress.errors.load(Relaxed),
            trigger: Trigger::Manual,
        },
        comparisons: [const { None }; 4],
        tree: scan.tree,
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
