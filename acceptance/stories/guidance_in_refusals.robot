*** Settings ***
Documentation     Story #494, guidance in refusals and status: every refusal names the fix.
Library           ../WbLibrary.py
Test Tags         story-494
Test Teardown     Close The Folder


*** Test Cases ***
A word that is no command ends with 2
    [Documentation]    Passing: a word that is no command is the command used wrongly.
    In A Repository That Is Not Set Up
    Run Wb    frobnicate
    Exit Status Should Be    2

Where Watchbill is not set up, the refusal names the step that sets it up
    [Documentation]    Failing: wb check says Watchbill is not set up, but not that wb init sets it up.
    ...                #397 builds this; until then this test fails, and is not marked ongoing.
    In A Repository That Is Not Set Up
    Run Wb    check
    Exit Status Should Be    2
    Standard Error Should Contain    wb init
