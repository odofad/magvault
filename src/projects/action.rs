//! A request's action (`action:`): the words, the module each belongs to ([`Group`]: who
//! applies it, its log module, who may send it) and the fields it carries ([`Slot`]). Every
//! one is an exhaustive match, so a new action does not compile until it has its group and
//! its fields.

crate::text_enum! {
    /// A request's `action:`. The Project manager's actions (a Job card change is
    /// `requirements` too), then the admin's Encoder actions; serve applies both. A request
    /// built in code starts as `create` (`Request::default()`).
    #[derive(Default)]
    pub enum RequestAction {
        #[default]
        Create = "create",
        Merge = "merge",
        Approve = "approve",
        Rename = "rename",
        Requirements = "requirements",
        Close = "close",
        Reopen = "reopen",
        EncoderOpen = "encoder-open",
        EncoderPause = "encoder-pause",
        EncoderResume = "encoder-resume",
        JobRetry = "job-retry",
        JobCancel = "job-cancel",
        JobRequeue = "job-requeue",
        JobRequeueAll = "job-requeue-320p",
        JobPriority = "job-priority",
        JobNew = "job-new",
        LogItems = "log-items",
        NoteAdd = "note-add",
        ProxyFault = "proxy-fault",
        LogMag = "log-mag",
        LogCard = "log-card",
        LogComplete = "log-complete",
        LogReopen = "log-reopen",
        LogRelease = "log-release",
        /// What an import offers for a mag, taken (PLAN.md D31).
        LogImport = "log-import",
        ExportCreate = "export-create",
        ExportAdd = "export-add",
        ExportCheck = "export-check",
        MagMove = "mag-move",
        MagCopy = "mag-copy",
        MagRemove = "mag-remove",
        SettingsSave = "settings-save",
        KeyAdd = "key-add",
        KeyRevoke = "key-revoke",
        /// A person or a shared computer has access, or something of theirs changed (D72).
        AccessKeep = "access-keep",
        /// Their access is taken away: every key of theirs goes.
        AccessEnd = "access-end",
        /// The key of a computer of theirs.
        ComputerAdd = "computer-add",
        ReaderKeyAdd = "reader-key-add",
        ReaderKeySet = "reader-key-set",
        ZmagCopy = "zmag-copy",
        MagEvict = "mag-evict",
        MagUnevict = "mag-unevict",
        MagPurge = "mag-purge",
        MagPull = "mag-pull",
        PullCancel = "pull-cancel",
        MagLook = "mag-look",
        MagMend = "mag-mend",
        ZmagForget = "zmag-forget",
        ZmagCheck = "zmag-check",
        ZmagCheckStop = "zmag-check-stop",
        DriveFailing = "drive-failing",
        ProfileSave = "profile-save",
        ProfileDelete = "profile-delete",
        LocationAdd = "location-add",
        LocationRetire = "location-retire",
        LocationConfirm = "location-confirm",
        LocationMerge = "location-merge",
        PersonAdd = "person-add",
        PersonRename = "person-rename",
    }
}

/// The module a request belongs to: who applies it, which log module it goes under, and
/// who may send it. Every action has exactly one ([`RequestAction::group`]), so a new action
/// does not compile until it has one, and a new group not until it is dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The Project manager (and a Job card change).
    Project,
    /// The Encoder (admin only).
    Encoder,
    /// Logging (PLAN.md "Logging module"): any account that may send requests.
    Logging,
    /// The Library (PLAN.md "Library module", D7, D35): an export and its card, and a mag
    /// moved, copied or removed between projects.
    Library,
    /// Settings (admin only): new `path.conf` roots.
    Settings,
    /// The keys (admin only): a client key or a reader key added or revoked, or what a
    /// reader key may read changed.
    Keys,
    /// The Zmag manager (admin only): copies and their checks, auto-backup, evict, unevict, purge, forget, a
    /// cold pull asked for (`mag-pull`, which programs with the right may send too) or cancelled,
    /// and a drive SMART calls failing (`drive-failing`: its serial in `name`, what the
    /// helper said in `notes`).
    Zmag,
    /// The Profile editor (admin only, PLAN.md D51): a camera or encoder profile saved or
    /// deleted.
    Profiles,
    /// The shared lists (PLAN.md D37, D39): a location added, retired, or (from
    /// the field) confirmed or merged, by the admin or a
    /// producer, on the server only (a client key's queues do not take them).
    Lists,
}

impl Group {
    /// The module serve logs the request under.
    pub fn module(self) -> &'static str {
        match self {
            Group::Project => "project",
            Group::Encoder => "encoder",
            Group::Logging => "logging",
            Group::Library => "library",
            Group::Settings => "settings",
            Group::Keys => "keys",
            Group::Zmag => "zmag",
            Group::Profiles => "profiles",
            Group::Lists => "lists",
        }
    }

    /// The admin's only (the account serve runs as).
    pub fn admin_only(self) -> bool {
        match self {
            // Exports are the admin's (PLAN.md D35).
            Group::Encoder | Group::Settings | Group::Keys | Group::Zmag | Group::Profiles | Group::Library => true,
            Group::Project | Group::Logging | Group::Lists => false,
        }
    }
}

impl RequestAction {
    /// The fields this action carries (some optional: approve's `name`); a request file of
    /// this action with any other is refused.
    pub fn keys(self) -> &'static [Slot] {
        use RequestAction::*;
        use Slot as K;
        match self {
            Create => &[K::Name, K::Requirements, K::Notes],
            Merge => &[K::Project, K::Target],
            Approve | Rename => &[K::Project, K::Name],
            Requirements => &[K::Project, K::Requirements],
            Close | Reopen => &[K::Project],
            EncoderOpen | EncoderPause | EncoderResume | JobRequeueAll => &[],
            JobRetry | JobCancel | JobRequeue => &[K::Job],
            JobPriority => &[K::Job, K::Priority],
            JobNew => &[K::Mag, K::Profile, K::File, K::Priority],
            LogItems => &[K::Item, K::Log],
            NoteAdd => &[K::Mag, K::Item, K::Text],
            ProxyFault => &[K::Item, K::Text],
            LogMag => &[K::Mag, K::Operator],
            LogCard | LogComplete | LogReopen | LogRelease => &[K::Mag],
            LogImport => &[K::Mag, K::Item, K::Import],
            ExportCreate => &[K::Export, K::Project, K::Name],
            ExportAdd => &[K::Export, K::Mag],
            ExportCheck => &[K::Export],
            MagMove => &[K::Mag, K::Project, K::Target],
            MagCopy => &[K::Mag, K::Target],
            MagRemove => &[K::Mag, K::Project],
            SettingsSave => &[K::Setting],
            KeyAdd => &[K::Name, K::PublicKey],
            ReaderKeyAdd => &[K::Name, K::PublicKey, K::Folders, K::Limit, K::Pulls],
            ReaderKeySet => &[K::Name, K::Folders, K::Limit, K::Pulls],
            AccessKeep => &[K::User],
            AccessEnd => &[K::Account],
            ComputerAdd => &[K::Name, K::PublicKey, K::Account],
            KeyRevoke | ZmagForget | ZmagCheckStop => &[K::Name],
            ZmagCopy | ZmagCheck | MagMend => &[K::Mag, K::Name],
            MagEvict | MagUnevict | MagPurge | MagLook => &[K::Mag],
            MagPull => &[K::Mag, K::Reason],
            PullCancel => &[K::Pull],
            DriveFailing => &[K::Name, K::Notes],
            ProfileSave => &[K::Kind, K::Profile, K::New, K::From, K::Value],
            ProfileDelete => &[K::Kind, K::Profile],
            LocationAdd | LocationRetire | LocationConfirm | PersonAdd => &[K::Name],
            LocationMerge => &[K::Name, K::Target],
            PersonRename => &[K::Person, K::Name],
        }
    }

    pub fn group(self) -> Group {
        use RequestAction::*;
        match self {
            Create | Merge | Approve | Rename | Requirements | Close | Reopen => Group::Project,
            EncoderOpen | EncoderPause | EncoderResume | JobRetry | JobCancel | JobRequeue | JobRequeueAll
            | JobPriority | JobNew => Group::Encoder,
            LogItems | NoteAdd | ProxyFault | LogMag | LogCard | LogComplete | LogReopen | LogRelease | LogImport => {
                Group::Logging
            }
            ExportCreate | ExportAdd | ExportCheck | MagMove | MagCopy | MagRemove => Group::Library,
            SettingsSave => Group::Settings,
            KeyAdd | KeyRevoke | AccessKeep | AccessEnd | ComputerAdd | ReaderKeyAdd | ReaderKeySet => Group::Keys,
            ZmagCopy | MagEvict | MagUnevict | MagPurge | MagPull | PullCancel | MagLook | MagMend | ZmagForget
            | ZmagCheck | ZmagCheckStop | DriveFailing => Group::Zmag,
            ProfileSave | ProfileDelete => Group::Profiles,
            LocationAdd | LocationRetire | LocationConfirm | LocationMerge | PersonAdd | PersonRename => Group::Lists,
        }
    }

    /// The version line of its request file. Logging's fields came in version 2; every other
    /// action is written as version 1 had it, for a serve or a client not yet updated.
    pub fn format(self) -> &'static str {
        match self {
            RequestAction::LogItems
            | RequestAction::NoteAdd
            | RequestAction::ProxyFault
            | RequestAction::LogMag
            | RequestAction::LogRelease
            | RequestAction::LogImport => "magvault-request/2",
            _ => "magvault-request/1",
        }
    }

    /// The admin's only: the Encoder, Settings, keys, zmags, profiles. Asking for a cold mag
    /// is for anybody here (PLAN.md D66): it deletes nothing.
    pub fn is_admin_only(self) -> bool {
        self.group().admin_only() && self != RequestAction::MagPull
    }

    /// The module serve logs the request under.
    pub fn module(self) -> &'static str {
        self.group().module()
    }
}

/// A field of a request file, after `action:`. Each action carries only its own
/// ([`RequestAction::keys`]); a file with another is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Project,
    Target,
    Name,
    Notes,
    Requirements,
    Job,
    Priority,
    Mag,
    /// `reason: <text>`: why a program asks for a mag (`mag-pull`).
    Reason,
    /// `pull: <id>`: a waiting cold pull (`pull-cancel`).
    Pull,
    Profile,
    /// `file:`, repeatable.
    File,
    Export,
    /// `setting: <key> <value>`, repeatable.
    Setting,
    PublicKey,
    /// `account: mg_thabo`: whose computer it is, or whose access ends (D72).
    Account,
    /// `user:` and a line of `users.txt` (`access-keep`).
    User,
    /// `folders: mags,proxies`: what a reader key may read.
    Folders,
    /// `kbps: <n>`: a reader key's speed limit; left out for none.
    Limit,
    /// `pulls: yes`: a reader key may ask for cold mags; left out for no.
    Pulls,
    /// `item: <id>`, repeatable: a clip (`log-items`, `note-add`, `proxy-fault`, `log-import`).
    Item,
    /// The logging fields that change (`log-items`): a line for each value, an empty one to
    /// clear the field.
    Log,
    /// `text: <note>` (`note-add`), or what the player said (`proxy-fault`).
    Text,
    /// `import: <source> <sha256> <least confidence>`: the import as it was shown (`log-import`).
    Import,
    /// `operator: <person's id>`: a mag's camera operator (`log-mag`); empty for none.
    Operator,
    /// A profile's type, `camera` or `encoder` (`profile-save`, `profile-delete`).
    Kind,
    /// `new: yes`: the profile is made, never written over one that is there.
    New,
    /// The profile a new one is copied from.
    From,
    /// `value: <key> <value>`, repeatable: a profile's fields as the editor has them.
    Value,
    /// A person on the people list, by id (`person-rename`).
    Person,
}

impl Slot {
    /// The words of its lines in the file.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Slot::Project => &["project"],
            Slot::Target => &["target"],
            Slot::Name => &["name"],
            Slot::Notes => &["notes"],
            // §14 allowed: the request file's `requirements:` key, not the action.
            Slot::Requirements => &["requirements"],
            Slot::Job => &["job"],
            Slot::Priority => &["priority"],
            Slot::Mag => &["mag"],
            Slot::Reason => &["reason"],
            Slot::Pull => &["pull"],
            Slot::Profile => &["profile"],
            Slot::File => &["file"],
            Slot::Export => &["export"],
            Slot::Setting => &["setting"],
            Slot::PublicKey => &["public_key"],
            Slot::Account => &["account"],
            Slot::User => &["user"],
            Slot::Folders => &["folders"],
            Slot::Limit => &["kbps"],
            Slot::Pulls => &["pulls"],
            Slot::Item => &["item"],
            Slot::Text => &["text"],
            Slot::Operator => &["operator"],
            Slot::Import => &["import"],
            Slot::Kind => &["kind"],
            Slot::New => &["new"],
            Slot::From => &["from"],
            Slot::Value => &["value"],
            Slot::Person => &["person"],
            Slot::Log => {
                &["type", "size", "movement", "person", "animal", "location", "description", "rating", "slow_motion"]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logging_lines_are_the_logging_fields() {
        let words: Vec<&str> = crate::cliplog::Field::ALL.iter().map(|f| f.word()).collect();
        assert_eq!(Slot::Log.words(), words);
    }

    #[test]
    fn every_action_is_in_one_group_with_its_log_module_and_admin_rule() {
        let mut by_group: Vec<(&str, bool, usize)> = Vec::new();
        for a in RequestAction::ALL {
            let g = a.group();
            let admins = g.admin_only() && *a != RequestAction::MagPull;
            assert_eq!((a.module(), a.is_admin_only()), (g.module(), admins), "{a}");
            match by_group.iter_mut().find(|(m, _, _)| *m == g.module()) {
                Some(row) => row.2 += 1,
                None => by_group.push((g.module(), g.admin_only(), 1)),
            }
        }
        by_group.sort();
        assert_eq!(
            by_group,
            [
                ("encoder", true, 9),
                ("keys", true, 7),
                ("library", true, 6),
                ("lists", false, 6),
                ("logging", false, 9),
                ("profiles", true, 2),
                ("project", false, 7),
                ("settings", true, 1),
                ("zmag", true, 12),
            ]
        );
    }
}
