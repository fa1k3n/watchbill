*** Settings ***
Documentation     Story #493, role orchestration: wb runs the roles by the rule table and stops at every gate.
Library           ../WbLibrary.py
Test Tags         story-493
Test Teardown     Close The Folder


*** Test Cases ***
wb start --dry-run of a plan that is not there starts nothing and says why
    [Documentation]    Ongoing: #367 builds wb start -n.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    start    -n    tester    no-such-plan
    Exit Status Should Be    1
    The Refusal Of Should Say    start tester    no-such-plan

wb init names the project's tests, which no build may change
    [Documentation]    Ongoing: #371 freezes the project's tests, and wb init proposes them.
    [Tags]    ongoing    WB-STORY-41    WB-VIEW-184
    In A Repository With A Test Folder That Is Not Set Up
    Set Up Watchbill
    Exit Status Should Be    0
    The Settings Should Name As The Tests    tests

wb doctor warns where the project's tests are not named, as only the tester's are then kept from a build
    [Documentation]    Ongoing: #371 has wb doctor warn where watchbill.yml has no tests.
    [Tags]    ongoing    WB-STORY-41    WB-VIEW-185
    In A Repository Set Up For Watchbill
    Look At The Machine
    The Machine Should Be Warned Of    tests
