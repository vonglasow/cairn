//! Why a request is refused: the kind, and the reason a machine reads.

use std::fmt;

/// What kind of answer a failure is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Understood, and it cannot be done.
    Refused,
    /// Not understood.
    Usage,
    /// The board or the node cannot be reached.
    Unreachable,
    /// Something nobody foresaw went wrong.
    Failed,
}

impl Kind {
    /// The word a machine reads.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Refused => "refused",
            Kind::Usage => "usage",
            Kind::Unreachable => "unreachable",
            Kind::Failed => "failed",
        }
    }

    /// The exit code of the command line.
    pub fn exit_code(self) -> u8 {
        match self {
            Kind::Refused | Kind::Failed => 1,
            Kind::Usage => 2,
            Kind::Unreachable => 3,
        }
    }
}

macro_rules! reasons {
    ($($name:ident = $word:literal => $kind:ident,)*) => {
        /// The reason a machine branches on. A reason never changes its word.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Reason {
            $(
                #[doc = $word]
                $name,
            )*
        }

        impl Reason {
            /// Every reason, in the order declared.
            pub const ALL: &[Reason] = &[$(Reason::$name),*];

            /// The word a machine reads.
            pub fn as_str(self) -> &'static str {
                match self { $(Reason::$name => $word,)* }
            }

            /// The kind of failure this reason is.
            pub fn kind(self) -> Kind {
                match self { $(Reason::$name => Kind::$kind,)* }
            }

            /// The reason a word names.
            pub fn from_word(word: &str) -> Option<Reason> {
                match word { $($word => Some(Reason::$name),)* _ => None }
            }
        }
    };
}

reasons! {
    StoreBehind = "store-behind" => Unreachable,
    StoreNewer = "store-newer" => Unreachable,
    NotAStore = "not-a-store" => Unreachable,
    StoreUnreadable = "store-unreadable" => Unreachable,
    NotUnderstood = "not-understood" => Usage,
    NotAnExport = "not-an-export" => Refused,
    ExportPointsOutside = "export-points-outside" => Refused,
    TitleRequired = "title-required" => Refused,
    TitleNotOneLine = "title-not-one-line" => Refused,
    NotText = "not-text" => Refused,
    LabelRequired = "label-required" => Refused,
    NoSuchColour = "no-such-colour" => Refused,
    NoSuchScope = "no-such-scope" => Refused,
    LabelOutOfScope = "label-out-of-scope" => Refused,
    WaitsOnItself = "waits-on-itself" => Refused,
    WaitsOnRequired = "waits-on-required" => Refused,
    WaitsOnBothWays = "waits-on-both-ways" => Refused,
    WaitsOnSignAtBirth = "waits-on-sign-at-birth" => Refused,
    LabelNotOneLine = "label-not-one-line" => Refused,
    LabelHasNoFamily = "label-has-no-family" => Refused,
    LabelHolds = "label-holds" => Refused,
    LabelsBothWays = "labels-both-ways" => Refused,
    ReplacedNowhere = "replaced-nowhere" => Refused,
    NotADayFromToday = "not-a-day-from-today" => Refused,
    NotMadeByFixtures = "not-made-by-fixtures" => Refused,
    NoApplicationHere = "no-application-here" => Refused,
    AppNotOurs = "app-not-ours" => Refused,
    EntryNotOurs = "entry-not-ours" => Refused,
    PassingBuild = "passing-build" => Refused,
    BuiltFromSource = "built-from-source" => Refused,
    KeptByHomebrew = "kept-by-homebrew" => Refused,
    ReleasesOutOfReach = "releases-out-of-reach" => Refused,
    NoBinaryHere = "no-binary-here" => Refused,
    NotItsSum = "not-its-sum" => Refused,
    NotWritable = "not-writable" => Refused,
    ReplacedMoreThanOnce = "replaced-more-than-once" => Refused,
    ReplaceAlone = "replace-alone" => Refused,
    DescriptionBothWays = "description-both-ways" => Refused,
    NotAState = "not-a-state" => Refused,
    NotAnObjectiveState = "not-an-objective-state" => Refused,
    NotAPriority = "not-a-priority" => Refused,
    NotADay = "not-a-day" => Refused,
    NotARule = "not-a-rule" => Refused,
    NotADuration = "not-a-duration" => Refused,
    NegativeAmount = "negative-amount" => Refused,
    FinerThanASecond = "finer-than-a-second" => Refused,
    NoSuchTask = "no-such-task" => Refused,
    NoSuchSeries = "no-such-series" => Refused,
    NothingToChange = "nothing-to-change" => Refused,
    LabelSignAtCreation = "label-sign-at-creation" => Refused,
    NoSuchObjective = "no-such-objective" => Refused,
    NoSuchLabel = "no-such-label" => Refused,
    BlockerSignAtCreation = "blocker-sign-at-creation" => Refused,
    BlockerRequired = "blocker-required" => Refused,
    BlockedByItself = "blocked-by-itself" => Refused,
    LinkedToItself = "linked-to-itself" => Refused,
    BlockingCycle = "blocking-cycle" => Refused,
    BlockersBothWays = "blockers-both-ways" => Refused,
    LinkRequired = "link-required" => Refused,
    LinksBothWays = "links-both-ways" => Refused,
    LinkSignAtCreation = "link-sign-at-creation" => Refused,
    StillBlocked = "still-blocked" => Refused,
    ObjectiveRequired = "objective-required" => Refused,
    ObjectivesBothWays = "objectives-both-ways" => Refused,
    ObjectiveSignAtCreation = "objective-sign-at-creation" => Refused,
    NowhereToMove = "nowhere-to-move" => Refused,
    ObjectiveNowhereToGo = "objective-nowhere-to-go" => Refused,
    NotAnArrival = "not-an-arrival" => Refused,
    ObjectiveParentAndAfter = "objective-parent-and-after" => Refused,
    MoreThanOnePlace = "more-than-one-place" => Refused,
    NothingToLabel = "nothing-to-label" => Refused,
    NothingToArchive = "nothing-to-archive" => Refused,
    AlsoWithoutNumber = "also-without-number" => Refused,
    DayToCome = "day-to-come" => Refused,
    NotATime = "not-a-time" => Refused,
    MovedBehindItself = "moved-behind-itself" => Refused,
    DoneHoldsNoFocus = "done-holds-no-focus" => Refused,
    BlockedHoldsNoFocus = "blocked-holds-no-focus" => Refused,
    OtherColumn = "other-column" => Refused,
    AlreadyArchived = "already-archived" => Refused,
    NotArchived = "not-archived" => Refused,
    StepStillOpen = "step-still-open" => Refused,
    NoSuchStep = "no-such-step" => Refused,
    ConfigAlreadyThere = "config-already-there" => Refused,
    DoneAndNotDone = "done-and-not-done" => Refused,
    ObjectiveCarriesTasks = "objective-carries-tasks" => Refused,
    ObjectiveHoldsSubObjectives = "objective-holds-sub-objectives" => Refused,
    ObjectiveNamedByAView = "objective-named-by-a-view" => Refused,
    NotASubObjective = "not-a-sub-objective" => Refused,
    ObjectiveUnderItself = "objective-under-itself" => Refused,
    CountedTwice = "counted-twice" => Refused,
    NoSuchBackup = "no-such-backup" => Refused,
    NoBackup = "no-backup" => Refused,
    DamagedBackup = "damaged-backup" => Refused,
    NoSuchChange = "no-such-change" => Refused,
    NothingWaiting = "nothing-waiting" => Refused,
    AlreadyApplied = "already-applied" => Refused,
    NothingToRollBack = "nothing-to-roll-back" => Refused,
    UndoneMeanwhile = "undone-meanwhile" => Refused,
    NothingToUndo = "nothing-to-undo" => Refused,
    NothingToRedo = "nothing-to-redo" => Refused,
    ChangedSince = "changed-since" => Refused,
    AlreadyDropped = "already-dropped" => Refused,
    NotDropped = "not-dropped" => Refused,
    EarlierChangeWaiting = "earlier-change-waiting" => Refused,
    NotOneOf = "not-one-of" => Refused,
    NotAField = "not-a-field" => Refused,
    NotALevel = "not-a-level" => Refused,
    ConfigNotToml = "config-not-toml" => Refused,
    ConfigUnknownKey = "config-unknown-key" => Refused,
    ConfigNotAbsolute = "config-not-absolute" => Refused,
    ConfigArchive = "config-archive" => Refused,
    ConfigFocus = "config-focus" => Refused,
    ConfigTime = "config-time" => Refused,
    ConfigWeekends = "config-weekends" => Refused,
    ConfigTimeMode = "config-time-mode" => Refused,
    ConfigWindow = "config-window" => Refused,
    ConfigIntro = "config-intro" => Refused,
    ConfigGhost = "config-ghost" => Refused,
    ConfigRecurrence = "config-recurrence" => Refused,
    ConfigNotWritten = "config-not-written" => Refused,
    ConfigMachineKey = "config-machine-key" => Refused,
    ConfigEmpty = "config-empty" => Refused,
    ConfigNotAKey = "config-not-a-key" => Refused,
    ConfigValue = "config-value" => Refused,
    ConfigNotEdited = "config-not-edited" => Refused,
    ConfigStoreKey = "config-store-key" => Refused,
    ConfigAnsweredKey = "config-answered-key" => Refused,
    NotesHoldTheBoard = "notes-hold-the-board" => Refused,
    NoNotesLeft = "no-notes-left" => Refused,
    ConfigEmptyGlobal = "config-empty-global" => Refused,
    ConfigNotSet = "config-not-set" => Refused,
    ColumnNotEmpty = "column-not-empty" => Refused,
    ColumnDeleted = "column-deleted" => Refused,
    NoSuchWorkspace = "no-such-workspace" => Refused,
    WorkspaceNotThere = "workspace-not-there" => Refused,
    WorkspaceKnown = "workspace-known" => Refused,
    NoClash = "no-clash" => Refused,
    NotAWorkspaceName = "not-a-workspace-name" => Refused,
    RemovingTheDefault = "removing-the-default" => Refused,
    ConfigNotAWorkspace = "config-not-a-workspace" => Refused,
    ConfigNotAWorkspaceStore = "config-not-a-workspace-store" => Refused,
    NotesNotMoved = "notes-not-moved" => Refused,
    NotThere = "not-there" => Refused,
    NoDebug = "no-debug" => Refused,
    RefNotValid = "ref-not-valid" => Refused,
    RefTaken = "ref-taken" => Refused,
    RefSignAtCreation = "ref-sign-at-creation" => Refused,
    RefsBothWays = "refs-both-ways" => Refused,
    FilterNotUnderstood = "filter-not-understood" => Usage,
    StoreUnusable = "store-unusable" => Unreachable,
    AlreadyAnOccurrence = "already-an-occurrence" => Refused,
    ConfigNothingToFill = "config-nothing-to-fill" => Refused,
    EveryRequired = "every-required" => Refused,
    FocusAndNot = "focus-and-not" => Refused,
    NoOccurrence = "no-occurrence" => Refused,
    NoSuchPlace = "no-such-place" => Refused,
    NoSuchView = "no-such-view" => Refused,
    NoSwitching = "no-switching" => Refused,
    NotAGlyphSet = "not-a-glyph-set" => Refused,
    NotATerminal = "not-a-terminal" => Refused,
    NotConfirmed = "not-confirmed" => Refused,
    NothingToLookFor = "nothing-to-look-for" => Refused,
    OccurrenceNotOpen = "occurrence-not-open" => Refused,
    SeriesActive = "series-active" => Refused,
    SeriesDeleteAsks = "series-delete-asks" => Refused,
    SeriesEndsBefore = "series-ends-before" => Refused,
    SeriesOff = "series-off" => Refused,
    SeriesStopped = "series-stopped" => Refused,
    ViewHoldsNothing = "view-holds-nothing" => Refused,
    ViewNameTaken = "view-name-taken" => Refused,
    ReadOnlyFormat = "read-only-format" => Refused,
    V1Workspace = "v1-workspace" => Refused,
    FileThere = "file-there" => Refused,
    NotWritten = "not-written" => Failed,
    NodeUnreachable = "node-unreachable" => Unreachable,
    MigrationNotEmpty = "migration-not-empty" => Refused,
    NoSuchSession = "no-such-session" => Refused,
    OutOfReach = "out-of-reach" => Refused,
    TerminalNotInstalled = "terminal-not-installed" => Refused,
    NotAFolder = "not-a-folder" => Refused,
    TieToWhat = "tie-to-what" => Refused,
    AsksNothing = "asks-nothing" => Refused,
    NotYourDevice = "not-your-device" => Refused,
    NotATicket = "not-a-ticket" => Refused,
    TicketSpent = "ticket-spent" => Refused,
    NoRecoveryWords = "no-recovery-words" => Refused,
    NotTheWords = "not-the-words" => Refused,
    OtherWords = "other-words" => Refused,
    WorkspaceLocked = "workspace-locked" => Refused,
    WrongPassword = "wrong-password" => Refused,
    NoPassword = "no-password" => Refused,
    BadSignature = "bad-signature" => Refused,
    AnchorFull = "anchor-full" => Refused,
    AnchorBusy = "anchor-busy" => Refused,
    NoServer = "no-server" => Refused,
    NothingToMigrate = "nothing-to-migrate" => Refused,
    ConfigBackup = "config-backup" => Refused,
    BoardDamaged = "board-damaged" => Refused,
    NotInTheTrash = "not-in-the-trash" => Refused,
    NoSuchDevice = "no-such-device" => Refused,
    DeviceIsThisOne = "device-is-this-one" => Refused,
    NotAnHour = "not-an-hour" => Refused,
    ReminderWithoutDeadline = "reminder-without-deadline" => Refused,
    UntilWithoutDeadline = "until-without-deadline" => Refused,
    PlaceUnreachable = "place-unreachable" => Unreachable,
    GitOff = "git-off" => Refused,
    WorktreeOfWhat = "worktree-of-what" => Refused,
    NotARepository = "not-a-repository" => Refused,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A request cairn will not or cannot do: the reason, and what was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The reason a machine branches on.
    pub reason: Reason,
    /// What was found, for the person and the debug report.
    pub detail: String,
}

impl Refusal {
    /// A refusal for this reason, with what was found.
    pub fn new(reason: Reason, detail: impl Into<String>) -> Refusal {
        Refusal {
            reason,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.reason, self.detail)
    }
}

impl std::error::Error for Refusal {}

impl From<loro::LoroError> for Refusal {
    fn from(e: loro::LoroError) -> Refusal {
        Refusal::new(Reason::StoreUnreadable, e.to_string())
    }
}

impl From<loro::LoroEncodeError> for Refusal {
    fn from(e: loro::LoroEncodeError) -> Refusal {
        Refusal::new(Reason::StoreUnreadable, e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_names_one_reason() {
        for &r in Reason::ALL {
            assert_eq!(Reason::from_word(r.as_str()), Some(r));
        }
        assert_eq!(Reason::from_word("no-such-word"), None);
    }

    #[test]
    fn the_kinds_give_the_exit_codes() {
        let cases = [
            (Reason::NoSuchTask, "refused", 1),
            (Reason::NotUnderstood, "usage", 2),
            (Reason::StoreBehind, "unreachable", 3),
            (Reason::StoreUnusable, "unreachable", 3),
        ];
        for (r, kind, code) in cases {
            assert_eq!(r.kind().as_str(), kind, "{r}");
            assert_eq!(r.kind().exit_code(), code, "{r}");
        }
        assert_eq!(Kind::Failed.exit_code(), 1);
        assert_eq!(Kind::Failed.as_str(), "failed");
    }

    #[test]
    fn a_refusal_says_its_reason_and_what_was_found() {
        let r = Refusal::new(Reason::NoSuchTask, "#9");
        assert_eq!(r.to_string(), "no-such-task: #9");
        let e: Refusal = loro::LoroError::DecodeError("x".into()).into();
        assert_eq!(e.reason, Reason::StoreUnreadable);
    }

    #[test]
    fn every_reason_is_counted() {
        assert_eq!(Reason::ALL.len(), 209);
        assert_eq!(Reason::NotThere.to_string(), "not-there");
    }
}
