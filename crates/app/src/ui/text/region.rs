//! Whose forms the characters Chinese, Japanese and Korean share are drawn
//! in, and which installed faces have them. Its own module as the one place
//! that knows the regions.

use crate::language::FontRegion;
use fontdb::Language;

/// A region with its own forms.
pub(super) struct Region {
    /// What the names of families made for it end with.
    ends: &'static str,
    /// The languages a font made for it is also named in.
    languages: &'static [Language],
    /// What such a font has, whatever it is called.
    letters: &'static [char],
    /// The families the systems ship for interfaces, best first.
    preferred: &'static [&'static str],
}

const JAPAN: Region = Region {
    ends: "JP",
    languages: &[Language::Japanese_Japan],
    letters: &['あ', 'ア', '直', '骨'],
    preferred: &["Hiragino Sans", "Yu Gothic UI", "Noto Sans CJK JP", "Noto Sans JP"],
};
const KOREA: Region = Region {
    ends: "KR",
    languages: &[Language::Korean_Korea],
    letters: &['가', '한', '글'],
    preferred: &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR", "Noto Sans KR"],
};
const SIMPLIFIED_CHINESE: Region = Region {
    ends: "SC",
    languages: &[Language::Chinese_PeoplesRepublicOfChina, Language::Chinese_Singapore],
    letters: &['这', '门', '直', '骨'],
    preferred: &["PingFang SC", "Microsoft YaHei UI", "Noto Sans CJK SC", "Noto Sans SC"],
};
const TAIWAN: Region = Region {
    ends: "TC",
    languages: &[Language::Chinese_Taiwan],
    letters: &['這', '門', '直', '骨'],
    preferred: &["PingFang TC", "Microsoft JhengHei UI", "Noto Sans CJK TC", "Noto Sans TC"],
};
const HONG_KONG: Region = Region {
    ends: "HK",
    languages: &[Language::Chinese_HongKongSAR, Language::Chinese_MacaoSAR],
    letters: &['這', '門', '直', '骨'],
    preferred: &["PingFang HK", "Noto Sans CJK HK", "Noto Sans HK"],
};
const REGIONS: [&Region; 5] = [&JAPAN, &KOREA, &SIMPLIFIED_CHINESE, &TAIWAN, &HONG_KONG];

impl Region {
    /// The language's own region, else the one of `locale` (such as
    /// `ko_KR.UTF-8`): Japan's unless it says otherwise.
    pub(super) fn of(region: FontRegion, locale: &str) -> &'static Region {
        let locale = locale.to_lowercase();
        let of_locale = |starts: &[&str]| starts.iter().any(|start| locale.starts_with(start));
        match region {
            FontRegion::Japan => &JAPAN,
            FontRegion::Korea => &KOREA,
            FontRegion::SimplifiedChinese => &SIMPLIFIED_CHINESE,
            FontRegion::Taiwan => &TAIWAN,
            FontRegion::HongKong => &HONG_KONG,
            FontRegion::None if of_locale(&["ko"]) => &KOREA,
            FontRegion::None if of_locale(&["zh_tw"]) => &TAIWAN,
            FontRegion::None if of_locale(&["zh_hk", "zh_mo"]) => &HONG_KONG,
            FontRegion::None if of_locale(&["zh"]) => &SIMPLIFIED_CHINESE,
            FontRegion::None => &JAPAN,
        }
    }

    /// Where `face` stands among the faces that say they are made for this
    /// region, least first; `None` when it doesn't say so. Whether it is, its
    /// letters tell ([`Region::written_with`]).
    pub(super) fn place(&self, face: &fontdb::FaceInfo) -> Option<usize> {
        let named = |name: &str| face.families.iter().any(|(family, _)| family == name);
        if let Some(place) = self.preferred.iter().position(|name| named(name)) {
            return Some(place);
        }
        let speaks = |region: &Region| face.families.iter().any(|(_, language)| region.languages.contains(language));
        let another = REGIONS.iter().any(|region| region.ends != self.ends && speaks(region));
        let ends = face.families.iter().any(|(family, _)| family.ends_with(self.ends));
        if !ends && (another || !speaks(self)) {
            return None;
        }
        let sans = face.families.iter().any(|(family, _)| family.contains("Sans") || family.contains("Gothic"));
        Some(self.preferred.len() + usize::from(!sans))
    }

    /// Whether a font with the characters `has` says can write the region's
    /// language.
    pub(super) fn written_with(&self, has: impl Fn(char) -> bool) -> bool {
        self.letters.iter().all(|letter| has(*letter))
    }
}

#[cfg(test)]
mod tests;
