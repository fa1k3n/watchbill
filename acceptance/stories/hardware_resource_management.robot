*** Settings ***
Documentation     Story #498, hardware resource management: resources held and recorded, never queued (#382).
Library           ../WbLibrary.py
Test Tags         story-498
Test Teardown     Close The Folder


*** Test Cases ***
wb log of a resource with no record says so and ends with 0
    [Documentation]    Ongoing: #394 builds wb log --resource.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    log    --resource    rig
    Exit Status Should Be    0

A second session on a local GPU of capacity one is refused, and names the session that holds it
    [Documentation]    Ongoing: #388 names the resources and takes them all or none; #391 gives a local resource its capacity and its leases. Today the organisation's file with resources is not read.
    [Tags]    ongoing    WB-STORY-81    WB-BUILD-297
    Two Plans On A Machine With One Local GPU
    A Session Of The Planner Runs On The Plan    brakes
    Run Wb    start    planner    pedal
    Exit Status Should Be    1
    The Refusal Of Should Say    start planner    limit:
    The Refusal Of Should Say    start planner    gpu
    The Refusal Of Should Say    start planner    brakes

wb status as JSON gives a local resource and the session that holds it
    [Documentation]    Ongoing: #391 adds a line to each exclusive local resource of wb status --format json, a line added to format 1. It gives no capacity: wb schedules nothing (#382).
    [Tags]    ongoing    WB-STORY-82    WB-STATUS-262
    Two Plans On A Machine With One Exclusive Local Resource
    A Session Of The Planner Runs On The Plan    brakes
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Every Line Of Standard Output Should Carry Format 1
    The Resource Should Be Held By    gpu    planner    brakes

A runner that uses a resource the organisation does not name is refused, as a limit
    [Documentation]    Ongoing: #388 refuses a need that names no resource of the organisation's file. Today uses is a key the organisation's file does not know.
    [Tags]    ongoing    WB-STORY-83    WB-BUILD-294
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Plan Of One Job    brakes
    The Organisation Has A Runner That Uses A Resource It Does Not Name    hil-rig-a
    Run Wb    start    planner    brakes
    Exit Status Should Be    1
    The Refusal Of Should Say    start planner    limit:
    The Refusal Of Should Say    start planner    hil-rig-a


*** Keywords ***
Two Plans On A Machine With One Local GPU
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Plan Of One Job    brakes
    A Plan Of One Job    pedal
    The Organisation Has A Local GPU Of Capacity One And A Runner That Uses It

Two Plans On A Machine With One Exclusive Local Resource
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Plan Of One Job    brakes
    A Plan Of One Job    pedal
    The Organisation Has An Exclusive Local Resource And A Runner That Uses It
