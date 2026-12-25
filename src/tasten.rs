//! Tastenkuerzel als Text („Strg+F9“), wie sie in den Einstellungen stehen.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Taste {
    pub mit: HOT_KEY_MODIFIERS,
    pub vk: u16,
}
const MIT: [(&str, HOT_KEY_MODIFIERS); 4] = [("Strg", MOD_CONTROL), ("Alt", MOD_ALT), ("Umschalt", MOD_SHIFT), ("Win", MOD_WIN)];
const NAMEN: [(&str, VIRTUAL_KEY); 21] = [
    ("Druck", VK_SNAPSHOT), ("Pause", VK_PAUSE), ("Rollen", VK_SCROLL), ("Leertaste", VK_SPACE), ("Einfg", VK_INSERT), ("Entf", VK_DELETE),
    ("Pos1", VK_HOME), ("Ende", VK_END), ("Bild auf", VK_PRIOR), ("Bild ab", VK_NEXT), ("Links", VK_LEFT), ("Rechts", VK_RIGHT), ("Oben", VK_UP), ("Unten", VK_DOWN),
    ("Eingabe", VK_RETURN), ("Tab", VK_TAB), ("Rücktaste", VK_BACK), ("Num +", VK_ADD), ("Num -", VK_SUBTRACT), ("Num *", VK_MULTIPLY), ("Num /", VK_DIVIDE),
];
impl Taste {
    pub fn lesen(t: &str) -> Option<Self> {
        let (mut mit, mut rest) = (HOT_KEY_MODIFIERS(0), t.trim());
        while let Some((_, m, r)) = MIT.iter().find_map(|(n, m)| Some((n, m, rest.strip_prefix(n)?.strip_prefix('+')?))) {
            (mit, rest) = (HOT_KEY_MODIFIERS(mit.0 | m.0), r);
        }
        let vk = if let Some((_, v)) = NAMEN.iter().find(|(n, _)| *n == rest) {
            v.0
        } else if let Some(n) = rest.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
            VK_F1.0 + n - 1
        } else if let Some(n) = rest.strip_prefix("Num ").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n < 10) {
            VK_NUMPAD0.0 + n
        } else {
            let mut z = rest.chars();
            z.next().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).filter(|_| z.next().is_none())? as u16
        };
        Some(Self { mit, vk })
    }
    pub fn text(self) -> String {
        let mut t = String::new();
        for (n, m) in MIT {
            if self.mit.0 & m.0 != 0 {
                t += n;
                t.push('+');
            }
        }
        let vk = self.vk;
        t + &match NAMEN.iter().find(|(_, v)| v.0 == vk) {
            Some((n, _)) => n.to_string(),
            None if (VK_F1.0..=VK_F24.0).contains(&vk) => format!("F{}", vk - VK_F1.0 + 1),
            None if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&vk) => format!("Num {}", vk - VK_NUMPAD0.0),
            None => char::from_u32(vk as u32).unwrap_or('?').to_string(),
        }
    }
    /// Was gerade gedrueckt ist, zum Aufnehmen eines neuen Kuerzels. Nur Strg oder Alt allein zaehlt noch nicht.
    pub fn gedrueckt() -> Option<Self> {
        let unten = |v: u16| unsafe { GetAsyncKeyState(v as i32) } as u16 & 0x8000 != 0;
        let mut mit = HOT_KEY_MODIFIERS(0);
        for (v, m) in [(VK_CONTROL, MOD_CONTROL), (VK_MENU, MOD_ALT), (VK_SHIFT, MOD_SHIFT), (VK_LWIN, MOD_WIN), (VK_RWIN, MOD_WIN)] {
            if unten(v.0) {
                mit.0 |= m.0;
            }
        }
        (0x08..0x88).map(|vk| Self { mit, vk }).find(|t| unten(t.vk) && Self::lesen(&t.text()) == Some(*t))
    }
    /// Warum sie nicht taugt
    pub fn einwand(self) -> Option<&'static str> {
        let zeichen = (0x30..=0x5a).contains(&self.vk);
        let nur = |m: HOT_KEY_MODIFIERS| self.mit.0 & !m.0 == 0;
        if zeichen && nur(MOD_SHIFT) || self.mit.0 == 0 && matches!(VIRTUAL_KEY(self.vk), VK_SPACE | VK_RETURN | VK_TAB | VK_BACK | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) {
            return Some("Damit tippst du oder steuerst im Spiel. Nimm Strg, Alt oder eine F-Taste dazu.");
        }
        if zeichen && self.mit.0 & (MOD_CONTROL.0 | MOD_ALT.0) == MOD_CONTROL.0 | MOD_ALT.0 {
            return Some("Strg+Alt ist dasselbe wie AltGr, damit tippst du @ und €.");
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hin_und_zurueck() {
        for t in ["Strg+F9", "Strg+Umschalt+Druck", "Alt+Umschalt+K", "F13", "Num 5", "Strg+Num +", "Pause", "Win+Bild ab", "Strg+7"] {
            assert_eq!(Taste::lesen(t).unwrap_or_else(|| panic!("{t}")).text(), t);
        }
        for t in ["", "Strg+", "Strg", "F25", "ä", "AB", "Num 12"] {
            assert_eq!(Taste::lesen(t), None, "{t}");
        }
        assert!(Taste::lesen("Umschalt+A").unwrap().einwand().is_some());
        assert!(Taste::lesen("Strg+Alt+E").unwrap().einwand().is_some());
        assert!(Taste::lesen("Strg+Druck").unwrap().einwand().is_none());
    }
}
