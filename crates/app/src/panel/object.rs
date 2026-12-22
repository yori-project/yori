//! Serde also accepts positional sequences for structs. Require JSON maps
//! while still letting the typed visitor detect duplicate fields.
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{fmt, marker::PhantomData};

#[derive(Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
struct Object<T>(#[serde(deserialize_with = "object")] T);

pub(super) fn parse<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> serde_json::Result<T> {
    serde_json::from_slice::<Object<T>>(bytes).map(|value| value.0)
}

pub(super) fn objects<'a, T: Deserialize<'a>, D: Deserializer<'a>>(de: D) -> Result<Vec<T>, D::Error> {
    Vec::<Object<T>>::deserialize(de).map(|items| items.into_iter().map(|v| v.0).collect())
}

pub(super) fn object<'a, T: Deserialize<'a>, D: Deserializer<'a>>(de: D) -> Result<T, D::Error> {
    struct Map<T>(PhantomData<T>);
    impl<'a, T: Deserialize<'a>> Visitor<'a> for Map<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<M: MapAccess<'a>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    de.deserialize_map(Map(PhantomData))
}
