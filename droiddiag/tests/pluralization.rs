use droiddiag::action::{Kind, Op, Outcome, count_text};
use droiddiag::lang;

#[test]
fn action_summaries_pluralize_each_action_and_failure_count_in_both_languages() {
    struct RestoreLanguage(bool);
    impl Drop for RestoreLanguage {
        fn drop(&mut self) {
            lang::set(self.0);
        }
    }

    let _restore = RestoreLanguage(lang::english());

    for (english, empty, singular, plural) in [
        (
            true,
            "no failures",
            "1 app disabled, 1 app removed, 1 app restored, 1 app installed, 1 failure",
            "2 apps disabled, 2 apps removed, 2 apps restored, 2 apps installed, 2 failures",
        ),
        (
            false,
            "aucun échec",
            "1 appli désactivée, 1 appli retirée, 1 appli remise, 1 appli installée, 1 échec",
            "2 applis désactivées, 2 applis retirées, 2 applis remises, 2 applis installées, 2 échecs",
        ),
    ] {
        lang::set(english);

        assert_eq!(count_text(&Outcome::default()), empty);

        let mut one = Outcome::default();
        one.done.extend([
            Op::new(Kind::Disable, "org.example.disabled"),
            Op::new(Kind::Uninstall, "org.example.removed"),
            Op::new(Kind::Restore, "org.example.restored"),
            Op::new(Kind::Install, "org.example.installed"),
        ]);
        one.refused.push((
            Op::new(Kind::Disable, "org.example.refused"),
            "refused".into(),
        ));
        assert_eq!(count_text(&one), singular);

        let mut many = Outcome::default();
        many.done.extend([
            Op::new(Kind::Disable, "org.example.disabled1"),
            Op::new(Kind::Disable, "org.example.disabled2"),
            Op::new(Kind::Uninstall, "org.example.removed1"),
            Op::new(Kind::Uninstall, "org.example.removed2"),
            Op::new(Kind::Restore, "org.example.restored1"),
            Op::new(Kind::Restore, "org.example.restored2"),
            Op::new(Kind::Install, "org.example.installed1"),
            Op::new(Kind::Install, "org.example.installed2"),
        ]);
        many.refused.extend([
            (
                Op::new(Kind::Disable, "org.example.refused1"),
                "refused".into(),
            ),
            (
                Op::new(Kind::Disable, "org.example.refused2"),
                "refused".into(),
            ),
        ]);
        assert_eq!(count_text(&many), plural);
    }
}
