/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */

/**
 * @file ngosen-gnome-theme.h
 * @brief Detects whether the GNOME Shell top bar is dark.
 *
 * Tray icons sit on the top bar, which the shell stylesheet paints, while the
 * settings portal reports the app colour scheme; the two often disagree (Yaru
 * paints a dark bar under the light scheme). See #374 for the KDE case.
 *
 * The stylesheet is found the way GNOME Shell does it: the User Themes
 * extension first, then the session mode's own stylesheet.
 */

#ifndef _FCITX5_NGOSEN_GNOME_THEME_H_
#define _FCITX5_NGOSEN_GNOME_THEME_H_

#include <optional>
#include <string>
#include <vector>

namespace fcitx {

    struct GnomeShellThemeInfo {
        // Name set in the User Themes extension; empty when the extension is
        // not enabled or no theme is chosen.
        std::string userThemeName;
        // GNOME_SHELL_SESSION_MODE, e.g. "ubuntu".  Empty means "user".
        std::string              sessionMode;
        std::string              home;
        std::string              dataHome;
        std::vector<std::string> dataDirs;
        // org.gnome.desktop.interface color-scheme without quotes, e.g. "prefer-light".
        std::string colorScheme;
        // Major version of gnome-shell, 0 when unknown.
        int shellMajorVersion = 0;
    };

    /**
     * @brief Builds the lookup inputs from the environment and gsettings.
     */
    GnomeShellThemeInfo gnomeShellThemeInfoFromEnv();

    /**
     * @brief Major version from a "GNOME Shell 51.1" line, 0 when there is none.
     */
    int gnomeShellMajorVersion(const std::string& versionLine);

    /**
     * @brief Tells whether XDG_CURRENT_DESKTOP names a GNOME Shell session.
     *
     * Desktops that only borrow the GNOME token (Budgie, Pantheon,
     * GNOME Flashback, ...) draw their own panel and are rejected.
     */
    bool isGnomeShellSession(const std::string& xdgCurrentDesktop);

    /**
     * @brief Reads the "#panel" rule of a GNOME Shell stylesheet.
     *
     * The text colour wins when present, because translucent bars take their
     * background from the wallpaper and the theme picks the text colour to
     * match.  Otherwise an opaque background colour decides.
     *
     * @return true for a dark bar, false for a light one, std::nullopt when
     *         the rule says neither.
     */
    std::optional<bool> isShellCssPanelDark(const std::string& css);

    /**
     * @brief Path of the stylesheet GNOME Shell paints the top bar with.
     */
    std::optional<std::string> gnomeShellStylesheet(const GnomeShellThemeInfo& info);

    /**
     * @brief Reports whether the GNOME Shell top bar is dark.
     *
     * Without a stylesheet on disk the bar is the built-in Adwaita one, which
     * GNOME 51 paints light only under color-scheme 'prefer-light'.
     *
     * @return std::nullopt when no stylesheet is readable and the shell is
     *         older than 51 or its version is unknown.
     */
    std::optional<bool> isGnomePanelDark(const GnomeShellThemeInfo& info);

    struct CinnamonThemeInfo {
        // org.cinnamon.theme name; empty or "cinnamon" means the built-in theme.
        std::string              themeName;
        std::string              home;
        std::string              dataHome;
        std::vector<std::string> dataDirs;
    };

    CinnamonThemeInfo cinnamonThemeInfoFromEnv();

    /**
     * @brief Tells whether the session is Cinnamon.
     *
     * fcitx5 started from the session autostart may lack XDG_CURRENT_DESKTOP,
     * so DESKTOP_SESSION is checked too.
     */
    bool isCinnamonSession(const std::string& xdgCurrentDesktop, const std::string& desktopSession);

    /**
     * @brief Tells whether the tray must get an icon name instead of a file path.
     *
     * Cinnamon's tray and swaybar cannot load a path; COSMIC's loads it but paints
     * it in one colour, which turns the coloured tile into a blank square.  Other
     * bars under Sway get the name too; waybar loads either.  Sway started from a
     * console has no XDG_CURRENT_DESKTOP, so SWAYSOCK counts when that is empty.
     */
    bool trayWantsIconName(const std::string& xdgCurrentDesktop, const std::string& desktopSession, const std::string& swaySock);

    enum class TrayIconStyle {
        Tile,
        PlainWhite,
        PlainBlack
    };

    /**
     * @brief Name of the tray icon for a mode's base name ("fcitx-ngosen-off").
     *
     * Only the tile has a large copy. GNOME Shell keeps the normal name: its copy
     * already fills the top bar's icon box.
     */
    std::string trayIconName(const std::string& baseIconName, TrayIconStyle style, bool large, bool gnomeShell);

    /**
     * @brief Base name of the tray language code, "fcitx-ngosen-text-vi" or "fcitx-ngosen-text-en".
     */
    std::string trayTextIconName(bool vietnamese);

    /**
     * @brief Whether the tray marks an output charset: any but the two that write Unicode text.
     */
    bool charsetMarksTray(const std::string& charset);

    /**
     * @brief Base name of the marked tray icon: "fcitx-ngosen-legacy" for "fcitx-ngosen".
     */
    std::string trayMarkedIconName(const std::string& baseIconName);

    /**
     * @brief What to send the tray for a custom image: its path, or its file name without the
     * extension where the tray wants a name. Empty when the image cannot be read.
     */
    std::string customTrayIcon(const std::string& imagePath, bool wantsName);

    /**
     * @brief Icon names to try for the tray, best first.
     *
     * GNOME Shell gets the copies drawn with less margin, so the tile matches its own icons.
     */
    std::vector<std::string> trayIconNames(const std::string& iconName, const std::string& baseIconName, const std::string& xdgCurrentDesktop);

    /**
     * @brief Path of the stylesheet Cinnamon paints its panels with.
     */
    std::optional<std::string> cinnamonStylesheet(const CinnamonThemeInfo& info);

    /**
     * @brief Reports whether the Cinnamon panel is dark, from its "#panel" rule.
     *
     * Linux Mint pairs a dark panel theme with a light app theme by default.
     */
    std::optional<bool> isCinnamonPanelDark(const CinnamonThemeInfo& info);

    /**
     * @brief Tells whether the session is deepin's DDE.
     */
    bool isDeepinSession(const std::string& xdgCurrentDesktop);

    /**
     * @brief Reports whether the deepin dock is dark, from the appearance GlobalTheme.
     *
     * @return std::nullopt when the theme is unknown or automatic; the automatic
     *         one changes with the time of day.
     */
    std::optional<bool> isDeepinPanelDark(const std::string& globalTheme);

    /**
     * @brief Reads GlobalTheme (e.g. "nirvana.light") from deepin's appearance service.
     */
    std::string deepinGlobalThemeFromSession();

    /**
     * @brief The string in a busctl get-property reply such as `s "nirvana.light"`, or "".
     */
    std::string busctlStringValue(const std::string& reply);

} // namespace fcitx

#endif // _FCITX5_NGOSEN_GNOME_THEME_H_
