// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Request constructors and wire types from the pinned backend and teams
//! OpenAPI documents, supplemented by the desktop and add-on calls.
//! Optional fields distinguish omitted patches from explicit false or zero.
//! Extra keys round-trip newer server fields. For open payloads use Request::json.
macro_rules! record {
    ($name:ident { $($key:ident: $ty:ty $(= $wire:literal)?),* $(,)? }) => {
        #[doc = concat!("Wire fields for `", stringify!($name), "`. Missing fields stay absent on write.")]
        #[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $(
                #[serde($(rename = $wire,)? default, skip_serializing_if = "Option::is_none")]
                pub $key: Option<$ty>,
            )*
            /// Unknown fields retained when the record is sent back.
            #[serde(flatten)]
            pub additional: serde_json::Map<String, serde_json::Value>,
        }
    };
}

mod account;
mod admin;
mod automation;
mod billing;
mod machines;
mod organization;
mod projects;
mod tasks;
mod teams;
mod workspaces;

// These private modules contain only the wire API. Keep the flat public
// paths without maintaining a second list of every record and constructor.
pub use account::*;
pub use admin::*;
pub use automation::*;
pub use billing::*;
pub use machines::*;
pub use organization::*;
pub use projects::*;
pub use tasks::*;
pub use teams::*;
pub use workspaces::*;
