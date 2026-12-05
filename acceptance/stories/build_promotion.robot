*** Settings ***
Documentation     Story #500, build promotion and release verification: a build that is not a release says so.
Library           ../WbLibrary.py
Test Tags         story-500
Test Teardown     Close The Folder


*** Test Cases ***
A build names the build it was made in, and never says dev
    [Documentation]    Ongoing: #410 makes wb --version name its commit and its build, the same in a nightly build and in
    ...    its release, so no build says dev. Changed from the dev of #439 at the owner's answer to #630 (gap D17, 2026-12-05).
    [Tags]    ongoing    WB-STORY-127    WB-PKG-31
    In A Repository That Is Not Set Up
    Run Wb    --version
    Exit Status Should Be    0
    Standard Output Should Match    , build [^)]+\\)
    Standard Output Should Not Contain    dev

wb --version names its version, its commit and the build it was made in
    [Documentation]    Ongoing: #410 makes wb --version name the commit and the build, the same in a nightly build and in its release.
    [Tags]    ongoing    WB-STORY-127    WB-PKG-31
    In A Repository That Is Not Set Up
    Run Wb    --version
    Exit Status Should Be    0
    Standard Output Should Match    \\(commit [0-9a-f]{7,40}, build [^)]+\\)

Each record of a verification names its build and the sums of the RPMs it installed
    [Documentation]    Ongoing: #399 records a verification of a CI build of #410 in verification/runs/.
    [Tags]    ongoing    WB-STORY-128    WB-PKG-197
    Each Record Of A Verification Should Name Its Build And The Sums It Installed
