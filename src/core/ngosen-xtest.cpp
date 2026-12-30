/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-xtest.h"
#include "ngosen-log.h"
#include "ngosen-strings.h"

#include <cstdint>
#include <cstdlib>
#include <algorithm>
#include <cstring>
#include <ctime>
#include <dlfcn.h>
#include <string>
#include <utility>

namespace {
    bool envSet(const char* name) {
        const char* value = std::getenv(name);
        return value != nullptr && *value != 0;
    }

    // Loaded at run time so a system without the library still builds and runs.
    struct XcbConnection;
    struct XcbVoidCookie {
        unsigned int sequence;
    };
    using ConnectFn   = XcbConnection* (*)(const char*, int*);
    using HasErrorFn  = int (*)(XcbConnection*);
    using FlushFn     = int (*)(XcbConnection*);
    using FakeInputFn = XcbVoidCookie (*)(XcbConnection*, uint8_t, uint8_t, uint32_t, uint32_t, int16_t, int16_t, uint8_t);

    constexpr uint8_t KeyPress   = 2;
    constexpr uint8_t KeyRelease = 3;
    // XKB keycodes: evdev code + 8.
    constexpr uint8_t BackSpaceCode = 22;
    constexpr uint8_t LeftCode      = 113;
    // Right Shift: fcitx5 treats a lone left Shift tap as the switch to English.
    constexpr uint8_t RightShiftCode = 62;

    class XTest {
      public:
        XTest() {
            if (!envSet("DISPLAY") || envSet("WAYLAND_DISPLAY")) {
                return;
            }
            void* xcb   = dlopen("libxcb.so.1", RTLD_NOW | RTLD_LOCAL);
            void* xtest = dlopen("libxcb-xtest.so.0", RTLD_NOW | RTLD_LOCAL);
            if (xcb == nullptr || xtest == nullptr) {
                NGOSEN_WARN("XTEST unavailable: cannot load libxcb-xtest");
                return;
            }
            auto connect  = reinterpret_cast<ConnectFn>(dlsym(xcb, "xcb_connect"));
            auto hasError = reinterpret_cast<HasErrorFn>(dlsym(xcb, "xcb_connection_has_error"));
            auto flush    = reinterpret_cast<FlushFn>(dlsym(xcb, "xcb_flush"));
            auto fake     = reinterpret_cast<FakeInputFn>(dlsym(xtest, "xcb_test_fake_input"));
            if (connect == nullptr || hasError == nullptr || flush == nullptr || fake == nullptr) {
                NGOSEN_WARN("XTEST unavailable: missing xcb symbols");
                return;
            }
            XcbConnection* conn = connect(nullptr, nullptr);
            if (conn == nullptr || hasError(conn) != 0) {
                NGOSEN_WARN("XTEST unavailable: cannot open the display");
                return;
            }
            conn_      = conn;
            flush_     = flush;
            fakeInput_ = fake;
        }

        bool available() const {
            return fakeInput_ != nullptr;
        }

        void send(int count) const {
            if (count > 0) {
                for (int i = 0; i < count; ++i) {
                    tap(BackSpaceCode);
                }
            } else {
                fakeInput_(conn_, KeyPress, RightShiftCode, 0, 0, 0, 0, 0);
                for (int i = 0; i < -count; ++i) {
                    tap(LeftCode);
                }
                fakeInput_(conn_, KeyRelease, RightShiftCode, 0, 0, 0, 0, 0);
            }
            flush_(conn_);
        }

      private:
        void tap(uint8_t code) const {
            fakeInput_(conn_, KeyPress, code, 0, 0, 0, 0, 0);
            fakeInput_(conn_, KeyRelease, code, 0, 0, 0, 0, 0);
        }

        XcbConnection* conn_      = nullptr;
        FlushFn        flush_     = nullptr;
        FakeInputFn    fakeInput_ = nullptr;
    };

    struct XcbGenericError;
    struct XcbFocusReply {
        uint8_t  responseType;
        uint8_t  revertTo;
        uint16_t sequence;
        uint32_t length;
        uint32_t focus;
    };
    // The children follow it.
    struct XcbTreeReply {
        uint8_t  responseType;
        uint8_t  pad;
        uint16_t sequence;
        uint32_t length;
        uint32_t root;
        uint32_t parent;
    };
    struct XcbKeyEvent {
        uint8_t  responseType;
        uint8_t  detail;
        uint16_t sequence;
        uint32_t time;
        uint32_t root;
        uint32_t event;
        uint32_t child;
        int16_t  rootX;
        int16_t  rootY;
        int16_t  eventX;
        int16_t  eventY;
        uint16_t state;
        uint8_t  sameScreen;
        uint8_t  pad;
    };
    static_assert(sizeof(XcbKeyEvent) == 32, "X events are 32 bytes");
    struct XcbScreenIterator {
        const uint32_t* screen;
        int             rem;
        int             index;
    };
    using DisconnectFn    = void (*)(XcbConnection*);
    using GetSetupFn      = const void* (*)(XcbConnection*);
    using RootsIteratorFn = XcbScreenIterator (*)(const void*);
    using GetFocusFn      = XcbVoidCookie (*)(XcbConnection*);
    using FocusReplyFn    = XcbFocusReply* (*)(XcbConnection*, XcbVoidCookie, XcbGenericError**);
    using SendEventFn     = XcbVoidCookie (*)(XcbConnection*, uint8_t, uint32_t, uint32_t, const char*);
    using GetPropertyFn   = XcbVoidCookie (*)(XcbConnection*, uint8_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
    using QueryTreeFn     = XcbVoidCookie (*)(XcbConnection*, uint32_t);
    using TreeReplyFn     = XcbTreeReply* (*)(XcbConnection*, XcbVoidCookie, XcbGenericError**);
    using PropReplyFn     = void* (*)(XcbConnection*, XcbVoidCookie, XcbGenericError**);
    using PropValueFn     = void* (*)(const void*);
    using PropLengthFn    = int (*)(const void*);

    // Toolkits nest the focused window only a few levels deep.
    constexpr int      MaxWindowDepth = 8;
    constexpr uint32_t WmClassAtom    = 67;
    constexpr uint32_t StringAtom     = 31;

    constexpr uint32_t KeyPressMask   = 1;
    constexpr uint32_t KeyReleaseMask = 2;

    // Minecraft Java sets no window class, so GLFW copies the title, which ends in the game's version.
    bool isMinecraft(const std::string& windowClass) {
        return isStartsWith(windowClass, "Minecraft");
    }

    // Under Xwayland, XTEST input goes through the compositor, which asks the user first. Events sent to
    // the focused X window stay inside Xwayland and reach the client through its input method module like typed keys.
    class XSend {
      public:
        XSend() {
            if (!envSet("DISPLAY")) {
                return;
            }
            void* xcb = dlopen("libxcb.so.1", RTLD_NOW | RTLD_LOCAL);
            if (xcb == nullptr) {
                NGOSEN_WARN("Cannot send X key events: cannot load libxcb");
                return;
            }
            connect_       = reinterpret_cast<ConnectFn>(dlsym(xcb, "xcb_connect"));
            hasError_      = reinterpret_cast<HasErrorFn>(dlsym(xcb, "xcb_connection_has_error"));
            flush_         = reinterpret_cast<FlushFn>(dlsym(xcb, "xcb_flush"));
            disconnect_    = reinterpret_cast<DisconnectFn>(dlsym(xcb, "xcb_disconnect"));
            getSetup_      = reinterpret_cast<GetSetupFn>(dlsym(xcb, "xcb_get_setup"));
            rootsIterator_ = reinterpret_cast<RootsIteratorFn>(dlsym(xcb, "xcb_setup_roots_iterator"));
            getFocus_      = reinterpret_cast<GetFocusFn>(dlsym(xcb, "xcb_get_input_focus"));
            focusReply_    = reinterpret_cast<FocusReplyFn>(dlsym(xcb, "xcb_get_input_focus_reply"));
            sendEvent_     = reinterpret_cast<SendEventFn>(dlsym(xcb, "xcb_send_event"));
            getProperty_   = reinterpret_cast<GetPropertyFn>(dlsym(xcb, "xcb_get_property"));
            queryTree_     = reinterpret_cast<QueryTreeFn>(dlsym(xcb, "xcb_query_tree"));
            treeReply_     = reinterpret_cast<TreeReplyFn>(dlsym(xcb, "xcb_query_tree_reply"));
            propReply_     = reinterpret_cast<PropReplyFn>(dlsym(xcb, "xcb_get_property_reply"));
            propValue_     = reinterpret_cast<PropValueFn>(dlsym(xcb, "xcb_get_property_value"));
            propLength_    = reinterpret_cast<PropLengthFn>(dlsym(xcb, "xcb_get_property_value_length"));
            if (connect_ && hasError_ && flush_ && disconnect_ && getSetup_ && rootsIterator_ && getFocus_ && focusReply_ && sendEvent_) {
                open();
            } else {
                NGOSEN_WARN("Cannot send X key events: missing xcb symbols");
            }
        }

        bool available() const {
            return conn_ != nullptr;
        }

        bool send(int count) {
            const uint32_t window = focusWindow();
            if (window == 0) {
                return false;
            }
            for (int i = 0; i < count; ++i) {
                sendKey(window, KeyPress, BackSpaceCode, 0, 0);
                sendKey(window, KeyRelease, BackSpaceCode, 0, 0);
            }
            flush_(conn_);
            return true;
        }

        bool sendTimed(uint8_t code, uint16_t state, bool release) {
            if (!release) {
                // Focus may have moved to an app that would lose text.
                const uint32_t window = focusWindow();
                timed_window_         = window != 0 && isMinecraft(classOf(window)) ? window : 0;
                // The X server stamps keys with this clock too, so ours are newer than every typed one.
                timespec now{};
                clock_gettime(CLOCK_MONOTONIC, &now);
                const uint64_t ms = static_cast<uint64_t>(now.tv_sec) * 1000 + static_cast<uint64_t>(now.tv_nsec) / 1000000;
                timed_at_         = std::max(ms, timed_at_ + 1);
            }
            if (timed_window_ == 0 || conn_ == nullptr) {
                return false;
            }
            sendKey(timed_window_, release ? KeyRelease : KeyPress, code, static_cast<uint16_t>(state | XSentKeyState), static_cast<uint32_t>(timed_at_));
            return flush_(conn_) > 0;
        }

        // Only the window sendTimed() would send to.
        bool focusIsMinecraft() {
            const uint32_t window = focusWindow();
            return window != 0 && isMinecraft(classOf(window));
        }

        // The instance part of WM_CLASS. Chromium, as in Steam, focuses an inner window that has none.
        std::string focusedClass() {
            uint32_t window = focusWindow();
            for (int depth = 0; window != 0 && depth < MaxWindowDepth; ++depth) {
                std::string name = classOf(window);
                if (!name.empty())
                    return name;
                window = parentOf(window);
            }
            return {};
        }

      private:
        std::string classOf(uint32_t window) const {
            if (getProperty_ == nullptr || propReply_ == nullptr || propValue_ == nullptr || propLength_ == nullptr) {
                return {};
            }
            void* reply = propReply_(conn_, getProperty_(conn_, 0, window, WmClassAtom, StringAtom, 0, 64), nullptr);
            if (reply == nullptr) {
                return {};
            }
            const char*       value = static_cast<const char*>(propValue_(reply));
            const int         size  = propLength_(reply);
            const std::string name  = size > 0 ? std::string(value, strnlen(value, static_cast<size_t>(size))) : std::string();
            std::free(reply);
            return name;
        }

        // 0 for a top-level window.
        uint32_t parentOf(uint32_t window) const {
            if (queryTree_ == nullptr || treeReply_ == nullptr)
                return 0;
            XcbTreeReply* reply = treeReply_(conn_, queryTree_(conn_, window), nullptr);
            if (reply == nullptr)
                return 0;
            const uint32_t parent = reply->parent == reply->root ? 0 : reply->parent;
            std::free(reply);
            return parent;
        }

        uint32_t focusWindow() {
            // Xwayland restarts when the compositor stops it while no X client is left.
            if (hasError_(conn_) != 0) {
                disconnect_(conn_);
                conn_ = nullptr;
                open();
                if (conn_ == nullptr) {
                    return 0;
                }
            }
            XcbFocusReply* reply = focusReply_(conn_, getFocus_(conn_), nullptr);
            if (reply == nullptr) {
                return 0;
            }
            const uint32_t window = reply->focus;
            std::free(reply);
            // None (0) and PointerRoot (1) are not client windows.
            return window <= 1 ? 0 : window;
        }

        void open() {
            XcbConnection* conn = connect_(nullptr, nullptr);
            if (conn == nullptr || hasError_(conn) != 0) {
                NGOSEN_WARN("Cannot send X key events: cannot open the display");
                if (conn != nullptr) {
                    disconnect_(conn);
                }
                return;
            }
            // xcb_screen_t starts with the root window.
            root_ = *rootsIterator_(getSetup_(conn)).screen;
            conn_ = conn;
        }

        void sendKey(uint32_t window, uint8_t type, uint8_t code, uint16_t state, uint32_t time) const {
            XcbKeyEvent event{};
            event.responseType = type;
            event.detail       = code;
            event.time         = time;
            event.state        = state;
            event.root         = root_;
            event.event        = window;
            event.sameScreen   = 1;
            sendEvent_(conn_, 1, window, type == KeyPress ? KeyPressMask : KeyReleaseMask, reinterpret_cast<const char*>(&event));
        }

        XcbConnection*  conn_          = nullptr;
        uint32_t        root_          = 0;
        uint32_t        timed_window_  = 0;
        uint64_t        timed_at_      = 0;
        ConnectFn       connect_       = nullptr;
        HasErrorFn      hasError_      = nullptr;
        FlushFn         flush_         = nullptr;
        DisconnectFn    disconnect_    = nullptr;
        GetSetupFn      getSetup_      = nullptr;
        RootsIteratorFn rootsIterator_ = nullptr;
        GetFocusFn      getFocus_      = nullptr;
        FocusReplyFn    focusReply_    = nullptr;
        SendEventFn     sendEvent_     = nullptr;
        GetPropertyFn   getProperty_   = nullptr;
        QueryTreeFn     queryTree_     = nullptr;
        TreeReplyFn     treeReply_     = nullptr;
        PropReplyFn     propReply_     = nullptr;
        PropValueFn     propValue_     = nullptr;
        PropLengthFn    propLength_    = nullptr;
    };

    const XTest& display() {
        static const XTest instance;
        return instance;
    }

    XSend& windowSender() {
        static XSend instance;
        return instance;
    }

    bool underXwayland() {
        return envSet("WAYLAND_DISPLAY") && windowSender().available();
    }

    std::function<bool(int)>& testSender() {
        static std::function<bool(int)> sender;
        return sender;
    }

    std::function<bool(int)>& testXSender() {
        static std::function<bool(int)> sender;
        return sender;
    }

    std::function<bool(int, int, bool)>& testTimedSender() {
        static std::function<bool(int, int, bool)> sender;
        return sender;
    }

    std::function<std::string()>& testXClass() {
        static std::function<std::string()> source;
        return source;
    }
} // namespace

bool xtestAvailable() {
    return testSender() ? true : display().available();
}

bool xtestSendKeys(int count) {
    if (testSender()) {
        return testSender()(count);
    }
    if (!display().available() || count == 0) {
        return false;
    }
    display().send(count);
    return true;
}

void setXTestSenderForTest(std::function<bool(int)> sender) {
    testSender() = std::move(sender);
}

bool xsendAvailable() {
    return testXSender() ? true : underXwayland();
}

bool xsendKeys(int count) {
    if (testXSender()) {
        return testXSender()(count);
    }
    if (count <= 0 || !underXwayland()) {
        return false;
    }
    return windowSender().send(count);
}

void setXSendSenderForTest(std::function<bool(int)> sender) {
    testXSender() = std::move(sender);
}

std::string xFocusedWindowClass() {
    if (testXClass()) {
        return testXClass()();
    }
    return underXwayland() ? windowSender().focusedClass() : std::string();
}

bool xFocusTakesOnlyNewerKeys() {
    if (testXClass()) {
        return isMinecraft(testXClass()());
    }
    return windowSender().available() && windowSender().focusIsMinecraft();
}

bool xsendTimedKey(uint8_t code, uint16_t state, bool release) {
    if (testTimedSender()) {
        return testTimedSender()(code, state, release);
    }
    return windowSender().available() && windowSender().sendTimed(code, state, release);
}

void setXTimedSenderForTest(std::function<bool(int, int, bool)> sender) {
    testTimedSender() = std::move(sender);
}

void setXFocusedClassForTest(std::function<std::string()> source) {
    testXClass() = std::move(source);
}
