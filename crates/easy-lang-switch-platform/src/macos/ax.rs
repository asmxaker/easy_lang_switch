//! Accessibility API: reading the text around the caret and replacing it.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
    AXUIElement, AXValue, AXValueType,
};
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFRange, CFRetained, CFString, CFType, ConcreteType,
};

const AX_VALUE: &str = "AXValue";
const AX_SELECTED_TEXT: &str = "AXSelectedText";
const AX_SELECTED_TEXT_RANGE: &str = "AXSelectedTextRange";
const AX_FOCUSED_UI_ELEMENT: &str = "AXFocusedUIElement";

fn attribute(name: &str) -> CFRetained<CFString> {
    CFString::from_str(name)
}

fn as_cf_type<T: ConcreteType + AsRef<CFType>>(value: &T) -> &CFType {
    AsRef::<CFType>::as_ref(value)
}

unsafe fn copy_attribute<T: ConcreteType>(
    element: &AXUIElement,
    name: &str,
) -> Option<CFRetained<T>> {
    let attribute = attribute(name);
    let mut raw: *const CFType = std::ptr::null();
    let error = unsafe { element.copy_attribute_value(&attribute, NonNull::from(&mut raw)) };
    if error != AXError(0) || raw.is_null() {
        return None;
    }
    let retained = unsafe { CFRetained::from_raw(NonNull::new(raw as *mut CFType)?) };
    retained.downcast::<T>().ok()
}

pub fn is_trusted(prompt: bool) -> bool {
    if !prompt {
        return unsafe { AXIsProcessTrusted() };
    }
    let key: &CFString = unsafe { kAXTrustedCheckOptionPrompt };
    let value: &CFBoolean = CFBoolean::new(true);
    let dict: CFRetained<CFDictionary<CFString, CFType>> =
        CFDictionary::from_slices(&[key], &[as_cf_type(value)]);
    // The generic parameters are phantom; AX only needs an opaque CFDictionary.
    let opaque: &CFDictionary =
        unsafe { &*(&*dict as *const CFDictionary<CFString, CFType> as *const CFDictionary) };
    unsafe { AXIsProcessTrustedWithOptions(Some(opaque)) }
}

/// The element with keyboard focus, if the app exposes it over AX.
pub fn focused_element() -> Option<CFRetained<AXUIElement>> {
    let system = unsafe { AXUIElement::new_system_wide() };
    // Don't let an unresponsive app block the hotkey for the default 6 seconds.
    unsafe {
        system.set_messaging_timeout(1.0);
    }
    unsafe { copy_attribute::<AXUIElement>(&system, AX_FOCUSED_UI_ELEMENT) }
}

pub fn selected_text(element: &AXUIElement) -> Option<String> {
    let text = unsafe { copy_attribute::<CFString>(element, AX_SELECTED_TEXT) }?;
    Some(text.to_string())
}

fn decode_range(value: &AXValue) -> Option<CFRange> {
    let mut range = CFRange {
        location: 0,
        length: 0,
    };
    let pointer = NonNull::new(&mut range as *mut CFRange as *mut c_void)?;
    let ok = unsafe { value.value(AXValueType::CFRange, pointer) };
    ok.then_some(range)
}

/// The element's text plus the caret position in UTF-16 units.
pub fn value_and_caret(element: &AXUIElement) -> Option<(String, usize)> {
    let value = unsafe { copy_attribute::<CFString>(element, AX_VALUE) }?;
    let range = unsafe { copy_attribute::<AXValue>(element, AX_SELECTED_TEXT_RANGE) }?;
    let range = decode_range(&range)?;
    let text = value.to_string();
    let caret = (range.location.max(0) as usize).min(text.encode_utf16().count());
    Some((text, caret))
}

fn set_range(element: &AXUIElement, location: usize, length: usize) -> bool {
    let mut range = CFRange {
        location: location as isize,
        length: length as isize,
    };
    let pointer = match NonNull::new(&mut range as *mut CFRange as *mut c_void) {
        Some(pointer) => pointer,
        None => return false,
    };
    let Some(value) = (unsafe { AXValue::new(AXValueType::CFRange, pointer) }) else {
        return false;
    };
    let attribute = attribute(AX_SELECTED_TEXT_RANGE);
    let error = unsafe { element.set_attribute_value(&attribute, as_cf_type(&*value)) };
    error == AXError(0)
}

/// Selects the last `chars` characters before the caret and verifies the app
/// actually applied the selection. Returns false when the element does not
/// expose a text range or ignores the request.
pub fn select_last_chars(element: &AXUIElement, chars: usize) -> bool {
    let Some((text, caret)) = value_and_caret(element) else {
        return false;
    };
    let units: Vec<u16> = text.encode_utf16().take(caret).collect();
    let prefix = String::from_utf16_lossy(&units);
    let mut seen = 0usize;
    let mut utf16_len = 0usize;
    let mut start = prefix.len();
    for (index, ch) in prefix.char_indices().rev() {
        if seen == chars {
            break;
        }
        start = index;
        utf16_len += ch.len_utf16();
        seen += 1;
    }
    if seen == 0 {
        return false;
    }
    let expected = &prefix[start..];
    if !set_range(element, caret.saturating_sub(utf16_len), utf16_len) {
        return false;
    }
    // Some apps report success but leave the selection where it was; only
    // trust the request if the selected text reads back as expected.
    selected_text(element).is_some_and(|selected| selected == expected)
}
