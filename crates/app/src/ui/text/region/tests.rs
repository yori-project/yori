use super::*;
use fontdb::Language::{Chinese_PeoplesRepublicOfChina, English_UnitedStates, Japanese_Japan};

fn face(families: &[(&str, Language)]) -> fontdb::FaceInfo {
    fontdb::FaceInfo {
        id: fontdb::ID::dummy(),
        source: fontdb::Source::File("unread.ttf".into()),
        index: 0,
        families: families.iter().map(|(name, language)| (name.to_string(), *language)).collect(),
        post_script_name: String::new(),
        style: fontdb::Style::Normal,
        weight: fontdb::Weight::NORMAL,
        stretch: fontdb::Stretch::Normal,
        monospaced: false,
    }
}

#[test]
fn a_face_is_a_regions_own_by_its_names_ending_or_its_name_in_the_language() {
    let japan = |families: &[(&str, Language)]| JAPAN.place(&face(families));
    let english = English_UnitedStates;
    assert_eq!(japan(&[("Hiragino Sans", english)]), Some(0), "shipped for interfaces, whatever else it says");
    assert_eq!(japan(&[("Noto Sans CJK JP", english)]), Some(2));
    assert_eq!(japan(&[("Example Sans JP", english)]), Some(4));
    assert_eq!(japan(&[("Example Mincho", english), ("例明朝", Japanese_Japan)]), Some(5), "after the sans ones");
    assert_eq!(japan(&[("Example Sans", english)]), None);
    assert_eq!(japan(&[("Noto Sans CJK SC", english)]), None);
    let chinese_too = [("Example Sans GB", english), ("例", Japanese_Japan), ("例", Chinese_PeoplesRepublicOfChina)];
    assert_eq!(japan(&chinese_too), None, "named in Chinese too: it may have the Chinese forms");
}

#[test]
fn the_language_says_the_region_and_the_locale_only_without_one() {
    let ends = |region, locale| Region::of(region, locale).ends;
    assert_eq!(ends(FontRegion::Japan, "zh_CN.UTF-8"), "JP");
    for (locale, region) in
        [("ko_KR.UTF-8", "KR"), ("zh_TW", "TC"), ("zh_HK", "HK"), ("zh_CN", "SC"), ("en_GB", "JP"), ("", "JP")]
    {
        assert_eq!(ends(FontRegion::None, locale), region, "{locale}");
    }
}

#[test]
fn a_font_without_the_regions_letters_cant_write_it() {
    assert!(JAPAN.written_with(|c| "あア直骨".contains(c)));
    assert!(!JAPAN.written_with(|c| "直骨".contains(c)), "a Chinese font has no kana");
}
