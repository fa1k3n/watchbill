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
