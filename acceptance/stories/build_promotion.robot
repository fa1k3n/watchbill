*** Settings ***
Documentation     Story #500, build promotion and release verification: a build that is not a release says so.
Library           ../WbLibrary.py
Test Tags         story-500
Test Teardown     Close The Folder


*** Test Cases ***
A build that is not a tag's says dev in its version
    [Documentation]    Ongoing: #439 makes wb --version name its commit, and dev where it is not a tag's.
    [Tags]    ongoing
    In A Repository That Is Not Set Up
    Run Wb    --version
    Exit Status Should Be    0
    Standard Output Should Contain    dev
