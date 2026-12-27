//! Written by `tools/read-shortcuts.py` from the default shortcuts that come with each program.

/// Each program's file name, and its keys with Ctrl, Ctrl+Shift, Ctrl+Alt and all three.
pub const LISTS: [(&str, super::Levels); 4] = [
    (
        "photoshop",
        [
            "BracketLeft BracketRight Comma Digit0 Digit1 Equal F4 F6 KeyA KeyB KeyC KeyD KeyE KeyF \
             KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX \
             KeyY KeyZ Minus Quote Semicolon Slash Tab",
            "BracketLeft BracketRight F4 F6 KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL \
             KeyN KeyO KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ Quote Semicolon Tab",
            "Digit0 KeyA KeyC KeyF KeyG KeyI KeyO KeyP KeyR KeyS KeyV KeyW KeyX KeyZ Semicolon",
            "KeyA KeyB KeyC KeyF KeyG KeyI KeyK KeyL KeyM KeyO KeyP KeyR KeyS KeyU KeyV KeyW KeyX Quote",
        ],
    ),
    (
        "illustrator",
        [
            "Backquote BracketLeft BracketRight Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 \
             Digit8 Equal F10 F11 F12 F6 F8 F9 KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK \
             KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ Minus Quote \
             Semicolon Slash",
            "BracketLeft BracketRight Comma Digit1 F10 F11 F6 F9 KeyA KeyB KeyC KeyD KeyE KeyF KeyG \
             KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyR KeyS KeyT KeyV KeyW KeyX KeyY KeyZ \
             Period Quote",
            "BracketLeft BracketRight Digit0 Digit2 Digit3 Digit5 Digit7 F6 KeyA KeyB KeyC KeyE KeyG \
             KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyV KeyW KeyX KeyY Quote \
             Semicolon Slash",
            "Comma Digit2 Digit3 Digit8 F6 KeyB KeyC KeyD KeyE KeyF KeyH KeyI KeyJ KeyK KeyM KeyO KeyS \
             KeyT KeyU KeyV KeyW KeyY Period",
        ],
    ),
    (
        "indesign",
        [
            "Backquote Backspace BracketLeft BracketRight Comma Delete Digit0 Digit1 Digit2 Digit3 \
             Digit4 Digit5 Digit6 Digit7 Digit8 End Enter Equal F10 F11 F12 F4 F5 F7 F9 Home KeyA KeyB \
             KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT \
             KeyU KeyV KeyW KeyX KeyY KeyZ Minus NumpadAdd NumpadSubtract PageDown PageUp Period Quote \
             Semicolon Tab",
            "ArrowDown ArrowLeft ArrowRight ArrowUp Backquote BracketLeft BracketRight Comma Enter \
             Equal F10 F11 F2 F9 KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyO \
             KeyP KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ NumpadEnter PageDown PageUp Period Quote \
             Semicolon Slash Tab",
            "ArrowDown ArrowLeft ArrowRight ArrowUp Backquote Backspace BracketLeft BracketRight Comma \
             Digit0 Digit1 Digit2 Digit3 Digit4 Digit6 Digit7 Enter Equal F11 IntlBackslash KeyC KeyE \
             KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyR KeyS KeyT KeyU KeyV KeyW KeyX \
             KeyY KeyZ PageDown PageUp Period Quote Semicolon Slash Tab",
            "ArrowDown ArrowLeft ArrowRight ArrowUp Backquote Backspace BracketLeft BracketRight Comma \
             Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Equal F9 IntlBackslash KeyA \
             KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyO KeyP KeyS KeyT KeyU KeyV KeyW \
             KeyX KeyY KeyZ PageDown PageUp Period Quote Slash Tab",
        ],
    ),
    (
        "adobe premiere pro",
        [
            "ArrowDown ArrowLeft ArrowRight ArrowUp Backquote BracketLeft BracketRight Digit0 Digit1 \
             Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 Equal KeyA KeyC KeyD KeyE KeyF \
             KeyG KeyI KeyK KeyL KeyM KeyN KeyO KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyZ Minus \
             Slash Space",
            "ArrowLeft ArrowRight BracketLeft BracketRight Comma Digit0 Digit1 KeyA KeyC KeyD KeyE KeyF \
             KeyG KeyH KeyI KeyK KeyL KeyM KeyO KeyP KeyR KeyS KeyT KeyV KeyW KeyX KeyZ Period \
             Semicolon Slash Space",
            "ArrowDown ArrowLeft ArrowRight ArrowUp BracketLeft BracketRight Digit0 Digit9 KeyA KeyC \
             KeyE KeyF KeyI KeyK KeyL KeyM KeyN KeyO KeyQ KeyR KeyS KeyV KeyW Quote",
            "ArrowLeft ArrowRight Digit0 Digit1 KeyM KeyN",
        ],
    ),
];
