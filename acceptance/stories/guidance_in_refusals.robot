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
    [Documentation]    Ongoing: wb check says Watchbill is not set up, but not yet that wb init sets it up. #397 builds it.
    [Tags]    ongoing
    In A Repository That Is Not Set Up
    Run Wb    check
    Exit Status Should Be    2
    The Refusal Of Should Say    check    wb init

Where Watchbill is set up and nothing differs, wb check holds and says nothing
    [Documentation]    Passing: check ends with 0 when all of it holds, and says nothing then.
    In A Repository Set Up For Watchbill
    A Person Who May Sign Is Named
    Run Wb    check
    Exit Status Should Be    0
    Standard Output Should Be Empty
