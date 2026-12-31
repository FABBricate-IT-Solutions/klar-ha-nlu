use crate::lang::Catalog;
use crate::rbac::RbacConfig;
use crate::session::Session;
use crate::types::{CustomSentence, HomeGraph, MatchControl, PolicyRule, Settings, SpeechBank};
use std::sync::{Arc, LazyLock};

pub struct ParseContext<'a> {
    pub text: &'a str,
    pub home: &'a HomeGraph,
    pub session: &'a Session,
    pub custom: &'a [CustomSentence],
    pub settings: &'a Settings,
    pub catalog: Arc<Catalog>,
    pub policies: &'a [PolicyRule],
    pub speech_bank: &'a SpeechBank,
    pub match_controls: &'a [MatchControl],
    pub rbac: Option<&'a RbacConfig>,
    /// A nested run that only asks what part of a sentence would do. It commits nothing and
    /// skips the mood guard, which is the one asking.
    pub(super) probe: bool,
}

impl<'a> ParseContext<'a> {
    pub fn new(
        text: &'a str,
        home: &'a HomeGraph,
        session: &'a Session,
        custom: &'a [CustomSentence],
        settings: &'a Settings,
        catalog: Arc<Catalog>,
    ) -> Self {
        Self {
            text,
            home,
            session,
            custom,
            settings,
            catalog,
            policies: &[],
            speech_bank: empty_bank(),
            match_controls: empty_controls(),
            rbac: None,
            probe: false,
        }
    }

    pub fn with_policies(mut self, policies: &'a [PolicyRule], speech_bank: &'a SpeechBank) -> Self {
        self.policies = policies;
        self.speech_bank = speech_bank;
        self
    }

    /// The same request seen through another session state.
    pub fn with_session<'b>(&'b self, session: &'b Session) -> ParseContext<'b>
    where
        'a: 'b,
    {
        ParseContext {
            text: self.text,
            home: self.home,
            session,
            custom: self.custom,
            settings: self.settings,
            catalog: self.catalog.clone(),
            policies: self.policies,
            speech_bank: self.speech_bank,
            match_controls: self.match_controls,
            rbac: self.rbac,
            probe: self.probe,
        }
    }

    pub fn with_match_controls(mut self, match_controls: &'a [MatchControl]) -> Self {
        self.match_controls = match_controls;
        self
    }

    pub fn with_rbac(mut self, rbac: Option<&'a RbacConfig>) -> Self {
        self.rbac = rbac;
        self
    }
}

fn empty_controls() -> &'static [MatchControl] {
    static CONTROLS: LazyLock<Vec<MatchControl>> = LazyLock::new(Vec::new);
    CONTROLS.as_slice()
}

fn empty_bank() -> &'static SpeechBank {
    static BANK: LazyLock<SpeechBank> = LazyLock::new(SpeechBank::default);
    &BANK
}
