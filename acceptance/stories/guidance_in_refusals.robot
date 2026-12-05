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

wb status of a plan it lists does not say the plan is not in the flow
    [Documentation]    Ongoing: #464, one rule for every heading and reason of wb status. Today a plan with no file is listed as waiting for you, and its reasons say it is not in the flow.
    [Tags]    ongoing    WB-STORY-9    WB-STATUS-193
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    Run Wb    status    brakes
    Exit Status Should Be    0
    Standard Output Should Contain    brakes
    Standard Output Should Not Contain    not in the flow
