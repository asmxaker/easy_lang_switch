/*
 * Dumps every enabled macOS input source as `keycode: unshifted shifted`.
 * Used to verify assets/layouts/ru-mac.json against the real system layout.
 *
 * Build: cc -framework Carbon tools/dump-layout.c -o /tmp/dump-layout
 * Run:   /tmp/dump-layout
 */
#include <Carbon/Carbon.h>
#include <stdio.h>

static const int KEYCODES[] = {
    50, 18,19,20,21,23,22,26,28,25,29, 27, 24,
    12,13,14,15,17,16,32,34,31,35, 33,30, 42,
    0, 1, 2, 3, 5, 4, 38,40, 37, 41, 39,
    6, 7, 8, 9, 11,46, 45, 43, 47, 44
};

static void dump(TISInputSourceRef src) {
    CFStringRef id = TISGetInputSourceProperty(src, kTISPropertyInputSourceID);
    char buf[256];
    CFStringGetCString(id, buf, sizeof(buf), kCFStringEncodingUTF8);
    printf("== %s\n", buf);
    CFDataRef data = TISGetInputSourceProperty(src, kTISPropertyUnicodeKeyLayoutData);
    if (!data) { printf("  (no ukl data)\n"); return; }
    const UCKeyboardLayout *layout = (const UCKeyboardLayout *)CFDataGetBytePtr(data);
    for (unsigned i = 0; i < sizeof(KEYCODES)/sizeof(KEYCODES[0]); i++) {
        UInt32 kc = (UInt32)KEYCODES[i];
        printf("  %3u:", kc);
        for (int shift = 0; shift < 2; shift++) {
            UInt32 dead = 0;
            UniChar chars[8];
            UniCharCount len = 0;
            UInt32 mods = shift ? (shiftKey >> 8) : 0;
            OSStatus st = UCKeyTranslate(layout, kc, kUCKeyActionDown, mods,
                                         LMGetKbdType(), 0, &dead, 8, &len, chars);
            if (st != noErr || len == 0) { printf("   ERR"); continue; }
            CFStringRef s = CFStringCreateWithCharacters(NULL, chars, len);
            char out[32];
            CFStringGetCString(s, out, sizeof(out), kCFStringEncodingUTF8);
            CFRelease(s);
            printf("  [%s]", out);
        }
        printf("\n");
    }
}

int main(void) {
    CFArrayRef list = TISCreateInputSourceList(NULL, true);
    CFIndex n = CFArrayGetCount(list);
    for (CFIndex i = 0; i < n; i++) {
        TISInputSourceRef src = (TISInputSourceRef)CFArrayGetValueAtIndex(list, i);
        CFStringRef id = TISGetInputSourceProperty(src, kTISPropertyInputSourceID);
        char buf[256];
        CFStringGetCString(id, buf, sizeof(buf), kCFStringEncodingUTF8);
        if (strstr(buf, "Russian") || strstr(buf, "US")) dump(src);
    }
    (void)n; (void)list;
    return 0;
}
