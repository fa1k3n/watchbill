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

wb run --dry-run names the next step of a plan, and starts nothing
    [Documentation]    Ongoing: #183 builds wb run. A plan with no file waits for the planner, so its next step is the planner's round.
    [Tags]    ongoing    WB-STORY-1    WB-BUILD-216
    A Plan Of One Job, Brakes
    Run Wb    run    -n    brakes
    Exit Status Should Be    0
    Wb Should Say    wb start planner brakes

wb run stops at a held plan, and names the step that releases it
    [Documentation]    Ongoing: #533 holds a plan, and #183 stops wb run at the hold as at any gate.
    [Tags]    ongoing    WB-STORY-2    WB-BUILD-213    WB-BUILD-214
    A Plan Of One Job, Brakes
    Run Wb    plan    hold    brakes    -m    The bench is in use.
    Exit Status Should Be    0
    Run Wb    run    brakes
    Exit Status Should Be    1
    The Refusal Of Should Say    run    wb plan release brakes

A held plan starts no role, and the refusal says who held it and how to release it
    [Documentation]    Ongoing: #533 builds wb plan hold and the refusal of wb start.
    [Tags]    ongoing    WB-STORY-3    WB-JOB-91    WB-BUILD-224
    A Plan Of One Job, Brakes
    Run Wb    plan    hold    brakes    -m    The bench is in use.
    Exit Status Should Be    0
    Run Wb    start    planner    brakes
    Exit Status Should Be    1
    The Refusal Of Should Say    start planner    wb plan release brakes
    The Refusal Of Should Say    start planner    ada@example.org

wb status as JSON says who held a plan
    [Documentation]    Ongoing: #533 adds held to the plan's line of wb status --format json, a field added to format 1.
    [Tags]    ongoing    WB-STORY-3    WB-STATUS-187
    A Plan Of One Job, Brakes
    Run Wb    plan    hold    brakes
    Exit Status Should Be    0
    Run Wb    status    --format    json
    Exit Status Should Be    0
    The Plan Should Be Held By    brakes    ada@example.org

wb stop of a plan where no session runs says so and ends with 1
    [Documentation]    Ongoing: #534 builds wb stop.
    [Tags]    ongoing    WB-STORY-4    WB-BUILD-231
    A Plan Of One Job, Brakes
    Run Wb    stop    brakes
    Exit Status Should Be    1
    The Refusal Of Should Say    stop    brakes

A session started and never ended is unknown in wb log, never done
    [Documentation]    Ongoing: #415 records how a session ended, and works out unknown from a stamp with no end. Today wb log says it is not known on this machine.
    [Tags]    ongoing    WB-STORY-5    WB-STATUS-182
    A Plan Of One Job, Brakes
    A Session Of The Planner Was Started On The Plan And Never Ended    brakes
    Run Wb    log    brakes
    Exit Status Should Be    0
    Standard Output Should Contain    planner round 1
    The Log Should Say The Session Ended    unknown

wb start starts a session out of sight, in tmux
    [Documentation]    Ongoing: #140 starts each session out of sight in tmux by default; --interactive keeps it in the terminal. Today the dry run says no session starts out of a person's sight.
    [Tags]    ongoing    WB-STORY-6    WB-BUILD-236
    The Organisation Has A Runner Cleared For The Planner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Run Wb    start    -n    planner    brakes
    Wb Should Say    tmux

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


*** Keywords ***
A Plan Of One Job, Brakes
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Exit Status Should Be    0
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
