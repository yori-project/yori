# Third-party code and fonts outside Cargo: the app

`cargo deny check` covers every Rust crate the app depends on (D11). It
can't see code that reaches `yori-app` another way, so that code is listed
here, with its licence. Each licence must be one D11 allows.

## Linked through libghostty-vt

`yori-vt` builds libghostty-vt from Ghostty's source at the commit
it pins and links the static archive into `yori-app`. What the archive
holds, and each part's licence, is in the notices that go with the
published crate.

## Fonts bundled with the app

`crates/app` builds these font files into `yori-app` (D32: OFL-1.1 is
allowed for bundled font files only, never code), unmodified, from each
project's own release, but for Manrope: its release is one variable
font, and its three weights here are static instances of it at 400, 500
and 600, made with fontTools' `varLib.instancer` (Manrope has no Reserved
Font Name). Their licence files are beside them in
`crates/app/fonts/` or `crates/app/layouts/scene/fonts/`. The licence lets them be bundled with any software
as long as they aren't sold on their own and keep their names and this
licence; a modified version may not use a Reserved Font Name.

| Font | Files | Version | From | Copyright | Licence |
|---|---|---|---|---|---|
| JetBrains Mono (terminals) | `JetBrainsMono-Regular.ttf`, `-Bold.ttf`, `-Italic.ttf`, `-BoldItalic.ttf` | 2.304 | github.com/JetBrains/JetBrainsMono, release v2.304 (`fonts/ttf/`) | Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono) | OFL-1.1 (`JetBrainsMono-OFL.txt`) |
| Manrope (the UI, by default) | `Manrope-Regular.ttf`, `-Medium.ttf`, `-SemiBold.ttf` | 4.505 | github.com/google/fonts, `ofl/manrope/Manrope[wght].ttf` (upstream github.com/sharanda/manrope) | Copyright 2018 The Manrope Project Authors (https://github.com/googlefonts/manrope) | OFL-1.1 (`Manrope-OFL.txt`) |
| IBM Plex Sans (the UI, as a setting) | `IBMPlexSans-Regular.ttf`, `-Medium.ttf`, `-SemiBold.ttf` | 3.005 (package @ibm/plex-sans 1.1.0) | github.com/IBM/plex, release @ibm/plex-sans@1.1.0 (`fonts/complete/ttf/`) | Copyright © 2017 IBM Corp. with Reserved Font Name "Plex" | OFL-1.1 (`IBMPlexSans-OFL.txt`) |
| IBM Plex Mono (Scene) | `IBMPlexMono-Regular.ttf`, `-Bold.ttf`, `-Italic.ttf`, `-BoldItalic.ttf` | 2.3 | IBM/plex via fonts-ibm-plex | Copyright 2017 IBM Corp. with Reserved Font Name "Plex" | OFL-1.1 (`layouts/scene/fonts/IBMPlexMono-OFL.txt`) |

Characters these lack come from the fonts installed on the machine, which
aren't shipped. On Linux, with no font for Japanese installed, the app offers
to download one from its publisher, unmodified (D32):

| Font | File | From | Copyright | Licence |
|---|---|---|---|---|
| Noto Sans JP | `NotoSansJP[wght].ttf` | github.com/google/fonts, `ofl/notosansjp/`, commit 295d98a7 | Copyright 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source' | OFL-1.1 |

The licence, as each carries it:


    -----------------------------------------------------------
    SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
    -----------------------------------------------------------

    PREAMBLE
    The goals of the Open Font License (OFL) are to stimulate worldwide
    development of collaborative font projects, to support the font creation
    efforts of academic and linguistic communities, and to provide a free and
    open framework in which fonts may be shared and improved in partnership
    with others.

    The OFL allows the licensed fonts to be used, studied, modified and
    redistributed freely as long as they are not sold by themselves. The
    fonts, including any derivative works, can be bundled, embedded,
    redistributed and/or sold with any software provided that any reserved
    names are not used by derivative works. The fonts and derivatives,
    however, cannot be released under any other type of license. The
    requirement for fonts to remain under this license does not apply
    to any document created using the fonts or their derivatives.

    DEFINITIONS
    "Font Software" refers to the set of files released by the Copyright
    Holder(s) under this license and clearly marked as such. This may
    include source files, build scripts and documentation.

    "Reserved Font Name" refers to any names specified as such after the
    copyright statement(s).

    "Original Version" refers to the collection of Font Software components as
    distributed by the Copyright Holder(s).

    "Modified Version" refers to any derivative made by adding to, deleting,
    or substituting -- in part or in whole -- any of the components of the
    Original Version, by changing formats or by porting the Font Software to a
    new environment.

    "Author" refers to any designer, engineer, programmer, technical
    writer or other person who contributed to the Font Software.

    PERMISSION & CONDITIONS
    Permission is hereby granted, free of charge, to any person obtaining
    a copy of the Font Software, to use, study, copy, merge, embed, modify,
    redistribute, and sell modified and unmodified copies of the Font
    Software, subject to the following conditions:

    1) Neither the Font Software nor any of its individual components,
    in Original or Modified Versions, may be sold by itself.

    2) Original or Modified Versions of the Font Software may be bundled,
    redistributed and/or sold with any software, provided that each copy
    contains the above copyright notice and this license. These can be
    included either as stand-alone text files, human-readable headers or
    in the appropriate machine-readable metadata fields within text or
    binary files as long as those fields can be easily viewed by the user.

    3) No Modified Version of the Font Software may use the Reserved Font
    Name(s) unless explicit written permission is granted by the corresponding
    Copyright Holder. This restriction only applies to the primary font name as
    presented to the users.

    4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
    Software shall not be used to promote, endorse or advertise any
    Modified Version, except to acknowledge the contribution(s) of the
    Copyright Holder(s) and the Author(s) or with their explicit written
    permission.

    5) The Font Software, modified or unmodified, in part or in whole,
    must be distributed entirely under this license, and must not be
    distributed under any other license. The requirement for fonts to
    remain under this license does not apply to any document created
    using the Font Software.

    TERMINATION
    This license becomes null and void if any of the above conditions are
    not met.

    DISCLAIMER
    THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
    EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
    MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
    OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
    COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
    INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
    DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
    FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
    OTHER DEALINGS IN THE FONT SOFTWARE.

## Extensions on Apple silicon and x86-64 Linux

The embedded portable runner uses wasmi, wasmi_collections, wasmi_core,
wasmi_ir, wasmparser and bitflags under Apache-2.0. The Mac isolation
probe uses libc under Apache-2.0. The runner also includes libm and spin
under MIT. The app prints the notices and licence texts with
`yori-app --third-party-notices`. The independent package locks in
`crates/app/panels` identify the exact versions.
