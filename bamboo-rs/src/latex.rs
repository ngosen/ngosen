// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! LaTeX commands typed for the Unicode symbol they stand for (#1445): `\alpha` is α,
//! `\mathcal{H}` is ℋ, `\tilde{G}` is G̃. Names and code points follow LaTeX and unicode-math, so
//! `\epsilon` is ϵ and `\varepsilon` is ε; letters are told apart by case, `\Gamma` from `\gamma`.

/// The symbol `command` stands for, `\` included, or `None` for anything else. Braces hold one
/// ASCII letter or digit.
pub fn latex_symbol(command: &str) -> Option<String> {
    let name = command.strip_prefix('\\')?;
    if let Some((style, inner)) = name.split_once('{') {
        let mut chars = inner.strip_suffix('}')?.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return None;
        };
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        return styled(style, c)
            .map(String::from)
            .or_else(|| accented(style, c));
    }
    let at = NAMES.binary_search_by(|(n, _)| n.cmp(&name)).ok()?;
    Some(NAMES[at].1.to_string())
}

/// Math alphabets: `c` in the style's block, or in Letterlike Symbols where the block leaves a
/// hole for a letter encoded there before it.
fn styled(style: &str, c: char) -> Option<char> {
    let (capital_a, small_a, holes): (u32, u32, &[(char, char)]) = match style {
        // Unicode tells script from calligraphic only with variation selectors; both take the one block.
        "mathcal" | "mathscr" => (0x1D49C, 0x1D4B6, SCRIPT_HOLES),
        "mathbb" => (0x1D538, 0x1D552, DOUBLE_STRUCK_HOLES),
        "mathfrak" => (0x1D504, 0x1D51E, FRAKTUR_HOLES),
        _ => return None,
    };
    if let Some(&(_, filled)) = holes.iter().find(|(letter, _)| *letter == c) {
        return Some(filled);
    }
    let code = match c {
        'A'..='Z' => capital_a + (c as u32 - 'A' as u32),
        'a'..='z' => small_a + (c as u32 - 'a' as u32),
        // Only double-struck has digits.
        '0'..='9' if style == "mathbb" => 0x1D7D8 + (c as u32 - '0' as u32),
        _ => return None,
    };
    char::from_u32(code)
}

/// `c` with the accent's combining mark, as one precomposed letter where Unicode has one (ã).
fn accented(accent: &str, c: char) -> Option<String> {
    let mark = match accent {
        "tilde" => '\u{0303}',
        "hat" => '\u{0302}',
        "bar" => '\u{0304}',
        "vec" => '\u{20D7}',
        "dot" => '\u{0307}',
        "ddot" => '\u{0308}',
        "check" => '\u{030C}',
        "breve" => '\u{0306}',
        _ => return None,
    };
    if let Some(&(_, _, composed)) = COMPOSED
        .iter()
        .find(|&&(base, m, _)| base == c && m == mark)
    {
        return Some(composed.to_string());
    }
    Some([c, mark].iter().collect())
}

const SCRIPT_HOLES: &[(char, char)] = &[
    ('B', 'ℬ'),
    ('E', 'ℰ'),
    ('F', 'ℱ'),
    ('H', 'ℋ'),
    ('I', 'ℐ'),
    ('L', 'ℒ'),
    ('M', 'ℳ'),
    ('R', 'ℛ'),
    ('e', 'ℯ'),
    ('g', 'ℊ'),
    ('o', 'ℴ'),
];
const DOUBLE_STRUCK_HOLES: &[(char, char)] = &[
    ('C', 'ℂ'),
    ('H', 'ℍ'),
    ('N', 'ℕ'),
    ('P', 'ℙ'),
    ('Q', 'ℚ'),
    ('R', 'ℝ'),
    ('Z', 'ℤ'),
];
const FRAKTUR_HOLES: &[(char, char)] =
    &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')];

// A letter or digit and a mark that NFC composes into one character, from Unicode's data.
#[rustfmt::skip]
const COMPOSED: &[(char, char, char)] = &[
    ('a', '\u{0303}', '\u{00E3}'), // ã
    ('e', '\u{0303}', '\u{1EBD}'), // ẽ
    ('i', '\u{0303}', '\u{0129}'), // ĩ
    ('n', '\u{0303}', '\u{00F1}'), // ñ
    ('o', '\u{0303}', '\u{00F5}'), // õ
    ('u', '\u{0303}', '\u{0169}'), // ũ
    ('v', '\u{0303}', '\u{1E7D}'), // ṽ
    ('y', '\u{0303}', '\u{1EF9}'), // ỹ
    ('A', '\u{0303}', '\u{00C3}'), // Ã
    ('E', '\u{0303}', '\u{1EBC}'), // Ẽ
    ('I', '\u{0303}', '\u{0128}'), // Ĩ
    ('N', '\u{0303}', '\u{00D1}'), // Ñ
    ('O', '\u{0303}', '\u{00D5}'), // Õ
    ('U', '\u{0303}', '\u{0168}'), // Ũ
    ('V', '\u{0303}', '\u{1E7C}'), // Ṽ
    ('Y', '\u{0303}', '\u{1EF8}'), // Ỹ
    ('a', '\u{0302}', '\u{00E2}'), // â
    ('c', '\u{0302}', '\u{0109}'), // ĉ
    ('e', '\u{0302}', '\u{00EA}'), // ê
    ('g', '\u{0302}', '\u{011D}'), // ĝ
    ('h', '\u{0302}', '\u{0125}'), // ĥ
    ('i', '\u{0302}', '\u{00EE}'), // î
    ('j', '\u{0302}', '\u{0135}'), // ĵ
    ('o', '\u{0302}', '\u{00F4}'), // ô
    ('s', '\u{0302}', '\u{015D}'), // ŝ
    ('u', '\u{0302}', '\u{00FB}'), // û
    ('w', '\u{0302}', '\u{0175}'), // ŵ
    ('y', '\u{0302}', '\u{0177}'), // ŷ
    ('z', '\u{0302}', '\u{1E91}'), // ẑ
    ('A', '\u{0302}', '\u{00C2}'), // Â
    ('C', '\u{0302}', '\u{0108}'), // Ĉ
    ('E', '\u{0302}', '\u{00CA}'), // Ê
    ('G', '\u{0302}', '\u{011C}'), // Ĝ
    ('H', '\u{0302}', '\u{0124}'), // Ĥ
    ('I', '\u{0302}', '\u{00CE}'), // Î
    ('J', '\u{0302}', '\u{0134}'), // Ĵ
    ('O', '\u{0302}', '\u{00D4}'), // Ô
    ('S', '\u{0302}', '\u{015C}'), // Ŝ
    ('U', '\u{0302}', '\u{00DB}'), // Û
    ('W', '\u{0302}', '\u{0174}'), // Ŵ
    ('Y', '\u{0302}', '\u{0176}'), // Ŷ
    ('Z', '\u{0302}', '\u{1E90}'), // Ẑ
    ('a', '\u{0304}', '\u{0101}'), // ā
    ('e', '\u{0304}', '\u{0113}'), // ē
    ('g', '\u{0304}', '\u{1E21}'), // ḡ
    ('i', '\u{0304}', '\u{012B}'), // ī
    ('o', '\u{0304}', '\u{014D}'), // ō
    ('u', '\u{0304}', '\u{016B}'), // ū
    ('y', '\u{0304}', '\u{0233}'), // ȳ
    ('A', '\u{0304}', '\u{0100}'), // Ā
    ('E', '\u{0304}', '\u{0112}'), // Ē
    ('G', '\u{0304}', '\u{1E20}'), // Ḡ
    ('I', '\u{0304}', '\u{012A}'), // Ī
    ('O', '\u{0304}', '\u{014C}'), // Ō
    ('U', '\u{0304}', '\u{016A}'), // Ū
    ('Y', '\u{0304}', '\u{0232}'), // Ȳ
    ('a', '\u{0307}', '\u{0227}'), // ȧ
    ('b', '\u{0307}', '\u{1E03}'), // ḃ
    ('c', '\u{0307}', '\u{010B}'), // ċ
    ('d', '\u{0307}', '\u{1E0B}'), // ḋ
    ('e', '\u{0307}', '\u{0117}'), // ė
    ('f', '\u{0307}', '\u{1E1F}'), // ḟ
    ('g', '\u{0307}', '\u{0121}'), // ġ
    ('h', '\u{0307}', '\u{1E23}'), // ḣ
    ('m', '\u{0307}', '\u{1E41}'), // ṁ
    ('n', '\u{0307}', '\u{1E45}'), // ṅ
    ('o', '\u{0307}', '\u{022F}'), // ȯ
    ('p', '\u{0307}', '\u{1E57}'), // ṗ
    ('r', '\u{0307}', '\u{1E59}'), // ṙ
    ('s', '\u{0307}', '\u{1E61}'), // ṡ
    ('t', '\u{0307}', '\u{1E6B}'), // ṫ
    ('w', '\u{0307}', '\u{1E87}'), // ẇ
    ('x', '\u{0307}', '\u{1E8B}'), // ẋ
    ('y', '\u{0307}', '\u{1E8F}'), // ẏ
    ('z', '\u{0307}', '\u{017C}'), // ż
    ('A', '\u{0307}', '\u{0226}'), // Ȧ
    ('B', '\u{0307}', '\u{1E02}'), // Ḃ
    ('C', '\u{0307}', '\u{010A}'), // Ċ
    ('D', '\u{0307}', '\u{1E0A}'), // Ḋ
    ('E', '\u{0307}', '\u{0116}'), // Ė
    ('F', '\u{0307}', '\u{1E1E}'), // Ḟ
    ('G', '\u{0307}', '\u{0120}'), // Ġ
    ('H', '\u{0307}', '\u{1E22}'), // Ḣ
    ('I', '\u{0307}', '\u{0130}'), // İ
    ('M', '\u{0307}', '\u{1E40}'), // Ṁ
    ('N', '\u{0307}', '\u{1E44}'), // Ṅ
    ('O', '\u{0307}', '\u{022E}'), // Ȯ
    ('P', '\u{0307}', '\u{1E56}'), // Ṗ
    ('R', '\u{0307}', '\u{1E58}'), // Ṙ
    ('S', '\u{0307}', '\u{1E60}'), // Ṡ
    ('T', '\u{0307}', '\u{1E6A}'), // Ṫ
    ('W', '\u{0307}', '\u{1E86}'), // Ẇ
    ('X', '\u{0307}', '\u{1E8A}'), // Ẋ
    ('Y', '\u{0307}', '\u{1E8E}'), // Ẏ
    ('Z', '\u{0307}', '\u{017B}'), // Ż
    ('a', '\u{0308}', '\u{00E4}'), // ä
    ('e', '\u{0308}', '\u{00EB}'), // ë
    ('h', '\u{0308}', '\u{1E27}'), // ḧ
    ('i', '\u{0308}', '\u{00EF}'), // ï
    ('o', '\u{0308}', '\u{00F6}'), // ö
    ('t', '\u{0308}', '\u{1E97}'), // ẗ
    ('u', '\u{0308}', '\u{00FC}'), // ü
    ('w', '\u{0308}', '\u{1E85}'), // ẅ
    ('x', '\u{0308}', '\u{1E8D}'), // ẍ
    ('y', '\u{0308}', '\u{00FF}'), // ÿ
    ('A', '\u{0308}', '\u{00C4}'), // Ä
    ('E', '\u{0308}', '\u{00CB}'), // Ë
    ('H', '\u{0308}', '\u{1E26}'), // Ḧ
    ('I', '\u{0308}', '\u{00CF}'), // Ï
    ('O', '\u{0308}', '\u{00D6}'), // Ö
    ('U', '\u{0308}', '\u{00DC}'), // Ü
    ('W', '\u{0308}', '\u{1E84}'), // Ẅ
    ('X', '\u{0308}', '\u{1E8C}'), // Ẍ
    ('Y', '\u{0308}', '\u{0178}'), // Ÿ
    ('a', '\u{030C}', '\u{01CE}'), // ǎ
    ('c', '\u{030C}', '\u{010D}'), // č
    ('d', '\u{030C}', '\u{010F}'), // ď
    ('e', '\u{030C}', '\u{011B}'), // ě
    ('g', '\u{030C}', '\u{01E7}'), // ǧ
    ('h', '\u{030C}', '\u{021F}'), // ȟ
    ('i', '\u{030C}', '\u{01D0}'), // ǐ
    ('j', '\u{030C}', '\u{01F0}'), // ǰ
    ('k', '\u{030C}', '\u{01E9}'), // ǩ
    ('l', '\u{030C}', '\u{013E}'), // ľ
    ('n', '\u{030C}', '\u{0148}'), // ň
    ('o', '\u{030C}', '\u{01D2}'), // ǒ
    ('r', '\u{030C}', '\u{0159}'), // ř
    ('s', '\u{030C}', '\u{0161}'), // š
    ('t', '\u{030C}', '\u{0165}'), // ť
    ('u', '\u{030C}', '\u{01D4}'), // ǔ
    ('z', '\u{030C}', '\u{017E}'), // ž
    ('A', '\u{030C}', '\u{01CD}'), // Ǎ
    ('C', '\u{030C}', '\u{010C}'), // Č
    ('D', '\u{030C}', '\u{010E}'), // Ď
    ('E', '\u{030C}', '\u{011A}'), // Ě
    ('G', '\u{030C}', '\u{01E6}'), // Ǧ
    ('H', '\u{030C}', '\u{021E}'), // Ȟ
    ('I', '\u{030C}', '\u{01CF}'), // Ǐ
    ('K', '\u{030C}', '\u{01E8}'), // Ǩ
    ('L', '\u{030C}', '\u{013D}'), // Ľ
    ('N', '\u{030C}', '\u{0147}'), // Ň
    ('O', '\u{030C}', '\u{01D1}'), // Ǒ
    ('R', '\u{030C}', '\u{0158}'), // Ř
    ('S', '\u{030C}', '\u{0160}'), // Š
    ('T', '\u{030C}', '\u{0164}'), // Ť
    ('U', '\u{030C}', '\u{01D3}'), // Ǔ
    ('Z', '\u{030C}', '\u{017D}'), // Ž
    ('a', '\u{0306}', '\u{0103}'), // ă
    ('e', '\u{0306}', '\u{0115}'), // ĕ
    ('g', '\u{0306}', '\u{011F}'), // ğ
    ('i', '\u{0306}', '\u{012D}'), // ĭ
    ('o', '\u{0306}', '\u{014F}'), // ŏ
    ('u', '\u{0306}', '\u{016D}'), // ŭ
    ('A', '\u{0306}', '\u{0102}'), // Ă
    ('E', '\u{0306}', '\u{0114}'), // Ĕ
    ('G', '\u{0306}', '\u{011E}'), // Ğ
    ('I', '\u{0306}', '\u{012C}'), // Ĭ
    ('O', '\u{0306}', '\u{014E}'), // Ŏ
    ('U', '\u{0306}', '\u{016C}'), // Ŭ
];

// Sorted by name, as the lookup searches it.
#[rustfmt::skip]
const NAMES: [(&str, char); 224] = [
    ("Box", '\u{25A1}'), // □
    ("Delta", '\u{0394}'), // Δ
    ("Diamond", '\u{25C7}'), // ◇
    ("Downarrow", '\u{21D3}'), // ⇓
    ("Gamma", '\u{0393}'), // Γ
    ("Im", '\u{2111}'), // ℑ
    ("Lambda", '\u{039B}'), // Λ
    ("Leftarrow", '\u{21D0}'), // ⇐
    ("Leftrightarrow", '\u{21D4}'), // ⇔
    ("Longleftarrow", '\u{27F8}'), // ⟸
    ("Longleftrightarrow", '\u{27FA}'), // ⟺
    ("Longrightarrow", '\u{27F9}'), // ⟹
    ("Omega", '\u{03A9}'), // Ω
    ("P", '\u{00B6}'), // ¶
    ("Phi", '\u{03A6}'), // Φ
    ("Pi", '\u{03A0}'), // Π
    ("Psi", '\u{03A8}'), // Ψ
    ("Re", '\u{211C}'), // ℜ
    ("Rightarrow", '\u{21D2}'), // ⇒
    ("S", '\u{00A7}'), // §
    ("Sigma", '\u{03A3}'), // Σ
    ("Theta", '\u{0398}'), // Θ
    ("Uparrow", '\u{21D1}'), // ⇑
    ("Updownarrow", '\u{21D5}'), // ⇕
    ("Upsilon", '\u{03A5}'), // Υ
    ("Xi", '\u{039E}'), // Ξ
    ("aleph", '\u{2135}'), // ℵ
    ("alpha", '\u{03B1}'), // α
    ("amalg", '\u{2A3F}'), // ⨿
    ("angle", '\u{2220}'), // ∠
    ("approx", '\u{2248}'), // ≈
    ("ast", '\u{2217}'), // ∗
    ("asymp", '\u{224D}'), // ≍
    ("because", '\u{2235}'), // ∵
    ("beta", '\u{03B2}'), // β
    ("beth", '\u{2136}'), // ℶ
    ("bigcap", '\u{22C2}'), // ⋂
    ("bigcirc", '\u{25EF}'), // ◯
    ("bigcup", '\u{22C3}'), // ⋃
    ("bigoplus", '\u{2A01}'), // ⨁
    ("bigotimes", '\u{2A02}'), // ⨂
    ("bigtriangledown", '\u{25BD}'), // ▽
    ("bigtriangleup", '\u{25B3}'), // △
    ("bigvee", '\u{22C1}'), // ⋁
    ("bigwedge", '\u{22C0}'), // ⋀
    ("bot", '\u{22A5}'), // ⊥
    ("bowtie", '\u{22C8}'), // ⋈
    ("bullet", '\u{2219}'), // ∙
    ("cap", '\u{2229}'), // ∩
    ("cdot", '\u{22C5}'), // ⋅
    ("cdots", '\u{22EF}'), // ⋯
    ("checkmark", '\u{2713}'), // ✓
    ("chi", '\u{03C7}'), // χ
    ("circ", '\u{2218}'), // ∘
    ("clubsuit", '\u{2663}'), // ♣
    ("coloneqq", '\u{2254}'), // ≔
    ("cong", '\u{2245}'), // ≅
    ("coprod", '\u{2210}'), // ∐
    ("copyright", '\u{00A9}'), // ©
    ("cup", '\u{222A}'), // ∪
    ("dagger", '\u{2020}'), // †
    ("daleth", '\u{2138}'), // ℸ
    ("dashv", '\u{22A3}'), // ⊣
    ("ddagger", '\u{2021}'), // ‡
    ("ddots", '\u{22F1}'), // ⋱
    ("delta", '\u{03B4}'), // δ
    ("diamond", '\u{22C4}'), // ⋄
    ("diamondsuit", '\u{2662}'), // ♢
    ("div", '\u{00F7}'), // ÷
    ("doteq", '\u{2250}'), // ≐
    ("dots", '\u{2026}'), // …
    ("downarrow", '\u{2193}'), // ↓
    ("ell", '\u{2113}'), // ℓ
    ("emptyset", '\u{2205}'), // ∅
    ("epsilon", '\u{03F5}'), // ϵ
    ("equiv", '\u{2261}'), // ≡
    ("eta", '\u{03B7}'), // η
    ("exists", '\u{2203}'), // ∃
    ("flat", '\u{266D}'), // ♭
    ("forall", '\u{2200}'), // ∀
    ("frown", '\u{2322}'), // ⌢
    ("gamma", '\u{03B3}'), // γ
    ("ge", '\u{2265}'), // ≥
    ("geq", '\u{2265}'), // ≥
    ("geqslant", '\u{2A7E}'), // ⩾
    ("gets", '\u{2190}'), // ←
    ("gg", '\u{226B}'), // ≫
    ("gimel", '\u{2137}'), // ℷ
    ("gtrsim", '\u{2273}'), // ≳
    ("hbar", '\u{210F}'), // ℏ
    ("heartsuit", '\u{2661}'), // ♡
    ("hookleftarrow", '\u{21A9}'), // ↩
    ("hookrightarrow", '\u{21AA}'), // ↪
    ("iff", '\u{27FA}'), // ⟺
    ("iiint", '\u{222D}'), // ∭
    ("iint", '\u{222C}'), // ∬
    ("impliedby", '\u{27F8}'), // ⟸
    ("implies", '\u{27F9}'), // ⟹
    ("in", '\u{2208}'), // ∈
    ("infty", '\u{221E}'), // ∞
    ("int", '\u{222B}'), // ∫
    ("iota", '\u{03B9}'), // ι
    ("kappa", '\u{03BA}'), // κ
    ("lambda", '\u{03BB}'), // λ
    ("land", '\u{2227}'), // ∧
    ("langle", '\u{27E8}'), // ⟨
    ("lceil", '\u{2308}'), // ⌈
    ("ldots", '\u{2026}'), // …
    ("le", '\u{2264}'), // ≤
    ("leftarrow", '\u{2190}'), // ←
    ("leftharpoonup", '\u{21BC}'), // ↼
    ("leftrightarrow", '\u{2194}'), // ↔
    ("leq", '\u{2264}'), // ≤
    ("leqslant", '\u{2A7D}'), // ⩽
    ("lesssim", '\u{2272}'), // ≲
    ("lfloor", '\u{230A}'), // ⌊
    ("ll", '\u{226A}'), // ≪
    ("lnot", '\u{00AC}'), // ¬
    ("longleftarrow", '\u{27F5}'), // ⟵
    ("longleftrightarrow", '\u{27F7}'), // ⟷
    ("longmapsto", '\u{27FC}'), // ⟼
    ("longrightarrow", '\u{27F6}'), // ⟶
    ("lor", '\u{2228}'), // ∨
    ("mapsto", '\u{21A6}'), // ↦
    ("measuredangle", '\u{2221}'), // ∡
    ("mho", '\u{2127}'), // ℧
    ("mid", '\u{2223}'), // ∣
    ("models", '\u{22A7}'), // ⊧
    ("mp", '\u{2213}'), // ∓
    ("mu", '\u{03BC}'), // μ
    ("nabla", '\u{2207}'), // ∇
    ("natural", '\u{266E}'), // ♮
    ("ne", '\u{2260}'), // ≠
    ("nearrow", '\u{2197}'), // ↗
    ("neg", '\u{00AC}'), // ¬
    ("neq", '\u{2260}'), // ≠
    ("nexists", '\u{2204}'), // ∄
    ("ni", '\u{220B}'), // ∋
    ("nmid", '\u{2224}'), // ∤
    ("notin", '\u{2209}'), // ∉
    ("nu", '\u{03BD}'), // ν
    ("nwarrow", '\u{2196}'), // ↖
    ("odot", '\u{2299}'), // ⊙
    ("oint", '\u{222E}'), // ∮
    ("omega", '\u{03C9}'), // ω
    ("ominus", '\u{2296}'), // ⊖
    ("oplus", '\u{2295}'), // ⊕
    ("oslash", '\u{2298}'), // ⊘
    ("otimes", '\u{2297}'), // ⊗
    ("parallel", '\u{2225}'), // ∥
    ("partial", '\u{2202}'), // ∂
    ("perp", '\u{27C2}'), // ⟂
    ("phi", '\u{03D5}'), // ϕ
    ("pi", '\u{03C0}'), // π
    ("pm", '\u{00B1}'), // ±
    ("pounds", '\u{00A3}'), // £
    ("prec", '\u{227A}'), // ≺
    ("preceq", '\u{2AAF}'), // ⪯
    ("prime", '\u{2032}'), // ′
    ("prod", '\u{220F}'), // ∏
    ("propto", '\u{221D}'), // ∝
    ("psi", '\u{03C8}'), // ψ
    ("rangle", '\u{27E9}'), // ⟩
    ("rceil", '\u{2309}'), // ⌉
    ("rfloor", '\u{230B}'), // ⌋
    ("rho", '\u{03C1}'), // ρ
    ("rightarrow", '\u{2192}'), // →
    ("rightharpoonup", '\u{21C0}'), // ⇀
    ("rightleftharpoons", '\u{21CC}'), // ⇌
    ("searrow", '\u{2198}'), // ↘
    ("setminus", '\u{2216}'), // ∖
    ("sharp", '\u{266F}'), // ♯
    ("sigma", '\u{03C3}'), // σ
    ("sim", '\u{223C}'), // ∼
    ("simeq", '\u{2243}'), // ≃
    ("smile", '\u{2323}'), // ⌣
    ("spadesuit", '\u{2660}'), // ♠
    ("sqcap", '\u{2293}'), // ⊓
    ("sqcup", '\u{2294}'), // ⊔
    ("sqrt", '\u{221A}'), // √
    ("sqsubseteq", '\u{2291}'), // ⊑
    ("sqsupseteq", '\u{2292}'), // ⊒
    ("star", '\u{22C6}'), // ⋆
    ("subset", '\u{2282}'), // ⊂
    ("subseteq", '\u{2286}'), // ⊆
    ("subsetneq", '\u{228A}'), // ⊊
    ("succ", '\u{227B}'), // ≻
    ("succeq", '\u{2AB0}'), // ⪰
    ("sum", '\u{2211}'), // ∑
    ("supset", '\u{2283}'), // ⊃
    ("supseteq", '\u{2287}'), // ⊇
    ("supsetneq", '\u{228B}'), // ⊋
    ("surd", '\u{221A}'), // √
    ("swarrow", '\u{2199}'), // ↙
    ("tau", '\u{03C4}'), // τ
    ("therefore", '\u{2234}'), // ∴
    ("theta", '\u{03B8}'), // θ
    ("times", '\u{00D7}'), // ×
    ("to", '\u{2192}'), // →
    ("top", '\u{22A4}'), // ⊤
    ("triangle", '\u{25B3}'), // △
    ("triangleleft", '\u{25C1}'), // ◁
    ("triangleq", '\u{225C}'), // ≜
    ("triangleright", '\u{25B7}'), // ▷
    ("uparrow", '\u{2191}'), // ↑
    ("updownarrow", '\u{2195}'), // ↕
    ("uplus", '\u{228E}'), // ⊎
    ("upsilon", '\u{03C5}'), // υ
    ("varepsilon", '\u{03B5}'), // ε
    ("varkappa", '\u{03F0}'), // ϰ
    ("varnothing", '\u{2205}'), // ∅
    ("varphi", '\u{03C6}'), // φ
    ("varpi", '\u{03D6}'), // ϖ
    ("varrho", '\u{03F1}'), // ϱ
    ("varsigma", '\u{03C2}'), // ς
    ("vartheta", '\u{03D1}'), // ϑ
    ("vdash", '\u{22A2}'), // ⊢
    ("vdots", '\u{22EE}'), // ⋮
    ("vee", '\u{2228}'), // ∨
    ("wedge", '\u{2227}'), // ∧
    ("wp", '\u{2118}'), // ℘
    ("wr", '\u{2240}'), // ≀
    ("xi", '\u{03BE}'), // ξ
    ("zeta", '\u{03B6}'), // ζ
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(command: &str) -> Option<String> {
        latex_symbol(command)
    }

    #[test]
    fn names_sorted_and_unique() {
        assert!(NAMES.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn names_tell_case_apart() {
        assert_eq!(sym("\\alpha").as_deref(), Some("α"));
        assert_eq!(sym("\\Gamma").as_deref(), Some("Γ"));
        assert_eq!(sym("\\gamma").as_deref(), Some("γ"));
        assert_eq!(sym("\\GAMMA"), None);
        assert_eq!(sym("\\Rightarrow").as_deref(), Some("⇒"));
        assert_eq!(sym("\\rightarrow").as_deref(), Some("→"));
    }

    #[test]
    fn names_follow_latex() {
        assert_eq!(sym("\\epsilon").as_deref(), Some("ϵ"));
        assert_eq!(sym("\\varepsilon").as_deref(), Some("ε"));
        assert_eq!(sym("\\phi").as_deref(), Some("ϕ"));
        assert_eq!(sym("\\varphi").as_deref(), Some("φ"));
        assert_eq!(sym("\\cdot").as_deref(), Some("\u{22C5}"));
        assert_eq!(sym("\\leq").as_deref(), Some("≤"));
        assert_eq!(sym("\\le").as_deref(), Some("≤"));
        assert_eq!(sym("\\times").as_deref(), Some("×"));
        assert_eq!(sym("\\infty").as_deref(), Some("∞"));
        assert_eq!(sym("\\iff").as_deref(), Some("⟺"));
    }

    #[test]
    fn not_commands() {
        for s in [
            "alpha",
            "\\",
            "\\foo",
            "\\alpha ",
            "$\\alpha$",
            "\\alpha{x}",
            "\\mathcal{}",
            "\\mathcal{ab}",
            "\\mathcal{H",
            "\\mathcal{é}",
            "\\tilde{+}",
            "\\mathcal{1}",
            "\\mathfrak{0}",
        ] {
            assert_eq!(sym(s), None, "{s}");
        }
    }

    #[test]
    fn math_alphabets() {
        assert_eq!(sym("\\mathcal{A}").as_deref(), Some("𝒜"));
        assert_eq!(sym("\\mathscr{A}").as_deref(), Some("𝒜"));
        assert_eq!(sym("\\mathcal{z}").as_deref(), Some("𝓏"));
        assert_eq!(sym("\\mathbb{A}").as_deref(), Some("𝔸"));
        assert_eq!(sym("\\mathbb{0}").as_deref(), Some("𝟘"));
        assert_eq!(sym("\\mathbb{9}").as_deref(), Some("𝟡"));
        assert_eq!(sym("\\mathfrak{g}").as_deref(), Some("𝔤"));
    }

    #[test]
    fn letters_held_in_letterlike_symbols() {
        let cases = [
            ("mathcal", "BEFHILMRego", "ℬℰℱℋℐℒℳℛℯℊℴ"),
            ("mathbb", "CHNPQRZ", "ℂℍℕℙℚℝℤ"),
            ("mathfrak", "CHIRZ", "ℭℌℑℜℨ"),
        ];
        for (style, letters, symbols) in cases {
            for (letter, symbol) in letters.chars().zip(symbols.chars()) {
                assert_eq!(
                    sym(&format!("\\{style}{{{letter}}}")),
                    Some(symbol.to_string()),
                    "{style} {letter}"
                );
            }
        }
        // Next to a hole the block is used as usual.
        assert_eq!(sym("\\mathcal{A}").as_deref(), Some("\u{1D49C}"));
        assert_eq!(sym("\\mathcal{C}").as_deref(), Some("\u{1D49E}"));
    }

    #[test]
    fn accents() {
        assert_eq!(sym("\\tilde{a}").as_deref(), Some("ã"));
        assert_eq!(sym("\\tilde{G}").as_deref(), Some("G\u{0303}"));
        assert_eq!(sym("\\hat{x}").as_deref(), Some("x\u{0302}"));
        assert_eq!(sym("\\hat{a}").as_deref(), Some("â"));
        assert_eq!(sym("\\bar{x}").as_deref(), Some("x\u{0304}"));
        assert_eq!(sym("\\bar{a}").as_deref(), Some("ā"));
        assert_eq!(sym("\\vec{v}").as_deref(), Some("v\u{20D7}"));
        assert_eq!(sym("\\dot{x}").as_deref(), Some("ẋ"));
        assert_eq!(sym("\\ddot{x}").as_deref(), Some("ẍ"));
        assert_eq!(sym("\\check{a}").as_deref(), Some("ǎ"));
        assert_eq!(sym("\\breve{a}").as_deref(), Some("ă"));
    }

    #[test]
    fn composed_pairs_are_one_character() {
        for &(base, mark, composed) in COMPOSED {
            assert!(
                base.is_ascii_alphanumeric() && !composed.is_ascii(),
                "{base}{mark}"
            );
        }
    }
}
