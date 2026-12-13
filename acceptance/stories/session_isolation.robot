*** Settings ***
Documentation     Story #495, session isolation and confidentiality: no session where the organisation has said nothing.
Library           ../WbLibrary.py
Test Tags         story-495
Test Teardown     Close The Folder


*** Test Cases ***
With no organisation's file, no prompt is handed out and the file is named
    [Documentation]    Passing: with no organisation's file, no AI is allowed (docs/revision.md).
    In A Repository Set Up For Watchbill
    Run Wb    prompt    coder
    Exit Status Should Not Be    0
    Standard Output Should Be Empty
    The Refusal Of Should Say    prompt    organisation

A runner marked local by the old key is refused, and the refusal says to name what it uses
    [Documentation]    Ongoing: #389 works out whether a runner is local, and refuses the key local.
    [Tags]    ongoing    WB-STORY-42    WB-CONF-135
    In A Repository Set Up For Watchbill
    A Person Who May Sign Is Named
    The Organisation Marks A Runner Local By The Key Local
    Ask For The Prompt Of The Planner On The Default Runner
    Exit Status Should Be    1
    Standard Output Should Be Empty
    The Refusal Of Should Say    prompt    uses

A runner that uses only local resources and reaches only this machine is local
    [Documentation]    Ongoing: #389 takes such a runner as local, so wb init does not warn that none is.
    [Tags]    ongoing    WB-STORY-42    WB-INIT-121
    In A Repository That Is Not Set Up
    The Organisation Has A Local Resource And A Runner That Uses It
    Set Up Watchbill
    Exit Status Should Be    0
    Standard Error Should Not Contain    no runner is

wb doctor says a runner marked local by the old key as a fault, and says to name what it uses
    [Documentation]    Ongoing: #389 has wb doctor say the key local of a runner as a fault, naming the runner, and say to write uses: with a local resource instead.
    [Tags]    ongoing    WB-STORY-42    WB-CONF-140
    In A Repository Set Up For Watchbill
    The Organisation Marks A Runner Local By The Key Local
    Run Wb    doctor
    Exit Status Should Be    1
    Wb Should Say    local-model    uses:
