install(DIRECTORY icons/ DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/"
    PATTERN .* EXCLUDE
    PATTERN *~ EXCLUDE)
# The name the menu and notifications look up; see ngosenIconName.
install(FILES icons/hicolor/scalable/apps/fcitx-ngosen.svg
    DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps" RENAME ngosen.svg)

# ── Status/tray icon coverage: hicolor status/ ────────────────────────────
# Engine resolves icons to absolute paths (see ngosen-engine.cpp
# subModeIconImpl) to bypass XDG icon theme lookup on non-Breeze themes.
# Install copies of every variant into hicolor status dirs (SVG + PNG).
set(NGOSEN_TILE_ICONS fcitx-ngosen fcitx-ngosen-off)
set(NGOSEN_STATUS_ICONS
    ${NGOSEN_TILE_ICONS}
    fcitx-ngosen-default fcitx-ngosen-default-black
    fcitx-ngosen-off-default fcitx-ngosen-off-default-black)
foreach(TEXT vi en)
    list(APPEND NGOSEN_STATUS_ICONS fcitx-ngosen-text-${TEXT}-default fcitx-ngosen-text-${TEXT}-default-black)
endforeach()

foreach(ICON ${NGOSEN_STATUS_ICONS})
    # status/ — system tray (SVG, renderable by most compositors)
    install(FILES icons/hicolor/scalable/apps/${ICON}.svg
        DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status"
        RENAME "${ICON}.svg")
endforeach()

# PNG tray icons: 22/24px status PNGs per icon (build-time, rsvg-convert).
# PNG is only a raster fallback; the resolver prefers SVG.
find_program(RSVG_CONVERT rsvg-convert REQUIRED)
set(NGOSEN_PNG_OUTPUTS)

function(ngosen_status_pngs NAME SVG)
    foreach(SIZE 22 24)
        set(DIR "${CMAKE_CURRENT_BINARY_DIR}/icons/hicolor/${SIZE}x${SIZE}/status")
        add_custom_command(OUTPUT ${DIR}/${NAME}.png
            COMMAND ${CMAKE_COMMAND} -E make_directory ${DIR}
            COMMAND ${RSVG_CONVERT} -w ${SIZE} -h ${SIZE} ${SVG} -o ${DIR}/${NAME}.png
            DEPENDS ${SVG}
            COMMENT "Generating ${SIZE}x${SIZE} status icon for ${NAME}")
        install(FILES ${DIR}/${NAME}.png
            DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/${SIZE}x${SIZE}/status")
        list(APPEND NGOSEN_PNG_OUTPUTS ${DIR}/${NAME}.png)
    endforeach()
    set(NGOSEN_PNG_OUTPUTS ${NGOSEN_PNG_OUTPUTS} PARENT_SCOPE)
endfunction()

foreach(ICON ${NGOSEN_STATUS_ICONS})
    ngosen_status_pngs(${ICON} "${CMAKE_CURRENT_SOURCE_DIR}/icons/hicolor/scalable/apps/${ICON}.svg")
endforeach()

# CMake has no floating-point maths, so the centre must come out whole.
function(ngosen_scaled_icon SOURCE SCALE OUT)
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${SOURCE})
    file(READ ${SOURCE} SVG)
    if(NOT SVG MATCHES "viewBox=\"(-?[0-9]+) (-?[0-9]+) ([0-9]+) ([0-9]+)\"")
        message(FATAL_ERROR "${SOURCE}: expected a whole-number viewBox")
    endif()
    math(EXPR CX "(2 * ${CMAKE_MATCH_1} + ${CMAKE_MATCH_3}) / 2")
    math(EXPR CY "(2 * ${CMAKE_MATCH_2} + ${CMAKE_MATCH_4}) / 2")
    string(REGEX REPLACE "(<svg[^>]*>)" "\\1<g transform=\"translate(${CX} ${CY}) scale(${SCALE}) translate(-${CX} -${CY})\">" SVG "${SVG}")
    string(REPLACE "</svg>" "</g></svg>" SVG "${SVG}")
    file(WRITE ${OUT} "${SVG}")
endfunction()

# GNOME's top bar fits icons to a 16 px box that its own icons nearly fill, so the margin that
# matches other trays leaves Ngó Sen's tile smaller there.
foreach(ICON ${NGOSEN_STATUS_ICONS})
    set(OUT "${CMAKE_CURRENT_BINARY_DIR}/icons/gnome/${ICON}-gnome.svg")
    # The language codes are already wider than the tile, so they can grow less before clipping.
    set(SCALE 1.3)
    if(ICON MATCHES "-text-")
        set(SCALE 1.1)
    endif()
    ngosen_scaled_icon("${CMAKE_CURRENT_SOURCE_DIR}/icons/hicolor/scalable/apps/${ICON}.svg" ${SCALE} ${OUT})
    install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status")
endforeach()

# Plasma ignores the icon path the engine sends and loads the Breeze icon of the same name.
foreach(ICON ${NGOSEN_TILE_ICONS})
    set(OUT "${CMAKE_CURRENT_BINARY_DIR}/icons/large/${ICON}-large.svg")
    ngosen_scaled_icon("${CMAKE_CURRENT_SOURCE_DIR}/icons/hicolor/scalable/apps/${ICON}.svg" 1.25 ${OUT})
    install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status")
    install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
    foreach(THEME breeze breeze-dark)
        foreach(SIZE 22 24)
            install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/${THEME}/status/${SIZE}")
        endforeach()
    endforeach()
    ngosen_status_pngs(${ICON}-large ${OUT})
endforeach()

# An orange dot on the Vietnamese icons while the output charset is not Unicode (TCVN3, VNI…),
# so text that would come out garbled is noticed before typing. Drawn as on Windows: a dot in
# the corner of the 32-unit icon, ringed in the colour under it.
set(NGOSEN_LEGACY_DOT "cx=\"26.2\" cy=\"26.2\" r=\"4.4\" fill=\"#f59e0b\" stroke-width=\"1.4\"")
set(NGOSEN_LEGACY_DIR "${CMAKE_CURRENT_BINARY_DIR}/icons/legacy")

# The tile is drawn on 0..32 inside a wider viewBox; any other icon has the dot mapped onto its
# whole viewBox.
function(ngosen_legacy_icon SOURCE RING TILE OUT)
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${SOURCE})
    file(READ ${SOURCE} SVG)
    set(DOT "<circle ${NGOSEN_LEGACY_DOT} stroke=\"${RING}\"/>")
    if(NOT TILE)
        if(NOT SVG MATCHES "viewBox=\"(-?[0-9]+) (-?[0-9]+) ([0-9]+) ([0-9]+)\"")
            message(FATAL_ERROR "${SOURCE}: expected a whole-number viewBox")
        endif()
        set(DOT "<g transform=\"translate(${CMAKE_MATCH_1} ${CMAKE_MATCH_2}) scale(${CMAKE_MATCH_3}) scale(0.03125)\">${DOT}</g>")
    endif()
    string(REPLACE "</svg>" "${DOT}</svg>" SVG "${SVG}")
    file(WRITE ${OUT} "${SVG}")
endfunction()

# Each Vietnamese icon, its ring and its marked name: the "-legacy" goes after the base name, so
# the engine adds the style suffix to it as to the plain name.
set(NGOSEN_LEGACY_ICONS
    "fcitx-ngosen|#1c6b5f|TRUE|fcitx-ngosen-legacy"
    "fcitx-ngosen-default|#202020|FALSE|fcitx-ngosen-legacy-default"
    "fcitx-ngosen-default-black|#1f1f1f|FALSE|fcitx-ngosen-legacy-default-black"
    "fcitx-ngosen-text-vi-default|#202020|FALSE|fcitx-ngosen-text-vi-legacy-default"
    "fcitx-ngosen-text-vi-default-black|#1f1f1f|FALSE|fcitx-ngosen-text-vi-legacy-default-black")
foreach(ENTRY ${NGOSEN_LEGACY_ICONS})
    string(REPLACE "|" ";" ENTRY "${ENTRY}")
    list(GET ENTRY 0 ICON)
    list(GET ENTRY 1 RING)
    list(GET ENTRY 2 TILE)
    list(GET ENTRY 3 NAME)

    set(OUT "${NGOSEN_LEGACY_DIR}/hicolor/${NAME}.svg")
    ngosen_legacy_icon("${CMAKE_CURRENT_SOURCE_DIR}/icons/hicolor/scalable/apps/${ICON}.svg" ${RING} ${TILE} ${OUT})
    install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
    install(FILES ${OUT} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status")
    ngosen_status_pngs(${NAME} ${OUT})

    set(SCALE 1.3)
    if(ICON MATCHES "-text-")
        set(SCALE 1.1)
    endif()
    set(GNOME "${NGOSEN_LEGACY_DIR}/gnome/${NAME}-gnome.svg")
    if(TILE)
        ngosen_scaled_icon(${OUT} ${SCALE} ${GNOME})
    else()
        # The dot goes on after the letter grows, or it would be pushed past the edge.
        set(GROWN "${NGOSEN_LEGACY_DIR}/gnome/${ICON}-grown.svg")
        ngosen_scaled_icon("${CMAKE_CURRENT_SOURCE_DIR}/icons/hicolor/scalable/apps/${ICON}.svg" ${SCALE} ${GROWN})
        ngosen_legacy_icon(${GROWN} ${RING} FALSE ${GNOME})
    endif()
    install(FILES ${GNOME} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status")

    if(TILE)
        set(LARGE "${NGOSEN_LEGACY_DIR}/large/${NAME}-large.svg")
        ngosen_scaled_icon(${OUT} 1.25 ${LARGE})
        install(FILES ${LARGE} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/status")
        install(FILES ${LARGE} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
        foreach(THEME breeze breeze-dark)
            foreach(SIZE 22 24)
                install(FILES ${LARGE} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/${THEME}/status/${SIZE}")
            endforeach()
        endforeach()
        ngosen_status_pngs(${NAME}-large ${LARGE})
    endif()

    foreach(THEME breeze breeze-dark)
        foreach(SIZE 22 24)
            set(BREEZE "${NGOSEN_LEGACY_DIR}/${THEME}/${SIZE}/${NAME}.svg")
            ngosen_legacy_icon("${CMAKE_CURRENT_SOURCE_DIR}/icons/${THEME}/status/${SIZE}/${ICON}.svg" ${RING} ${TILE} ${BREEZE})
            install(FILES ${BREEZE} DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/${THEME}/status/${SIZE}")
        endforeach()
    endforeach()
endforeach()

add_custom_target(ngosen_icons ALL DEPENDS ${NGOSEN_PNG_OUTPUTS})

install(FILES dictionaries/vietnamese.cm.dict
              dictionaries/LICENSE.vietnamese.cm.dict
              english-common.txt
              english-common.txt.license
              keep-words.txt
              keep-words.txt.license
              chat-shorthand.tsv
              chat-shorthand.tsv.license
              diacritics.timsen
              diacritics.timsen.license
              diacritics.names
              diacritics.names.license
        DESTINATION "${FCITX_INSTALL_PKGDATADIR}/ngosen")
# Sessions that LightDM starts (Cinnamon, Xfce, MATE) take profile.d, not the systemd user environment.
install(FILES 60-ngosen.conf DESTINATION lib/environment.d)
install(FILES ngosen.sh DESTINATION ${CMAKE_INSTALL_FULL_SYSCONFDIR}/profile.d)
# fcitx5 adds this input method to the first profile it builds on a Vietnamese desktop.
# Newer fcitx5 ships its own default/vi_VN that leaves Ngó Sen out (fcitx/fcitx5#1736), and
# two packages cannot own one file (#1120), so ours goes in only while fcitx5 has none. A file
# equal to ours is our own package's, left on the build machine.
set(NGOSEN_FCITX_DEFAULT_VI "${CMAKE_SYSROOT}${FCITX_INSTALL_PKGDATADIR}/default/vi_VN")
set(NGOSEN_INSTALL_DEFAULT_VI ON)
if (EXISTS "${NGOSEN_FCITX_DEFAULT_VI}")
    file(READ "${NGOSEN_FCITX_DEFAULT_VI}" _fcitx_default_vi)
    file(READ default/vi_VN _ngosen_default_vi)
    if (NOT _fcitx_default_vi STREQUAL _ngosen_default_vi)
        set(NGOSEN_INSTALL_DEFAULT_VI OFF)
    endif()
endif()
if (NGOSEN_INSTALL_DEFAULT_VI)
    install(FILES default/vi_VN DESTINATION "${FCITX_INSTALL_PKGDATADIR}/default")
else()
    message(STATUS "fcitx5 ships ${NGOSEN_FCITX_DEFAULT_VI}; not installing Ngó Sen's")
endif()
