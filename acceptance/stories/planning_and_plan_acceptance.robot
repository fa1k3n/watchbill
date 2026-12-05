*** Settings ***
Documentation     Story #492, planning and plan acceptance: a job becomes a signed plan in git.
Library           ../WbLibrary.py
Test Tags         story-492
Test Teardown     Close The Folder


*** Test Cases ***
A job added is listed as a job in no plan, and wb rm takes it out
    [Documentation]    Passing: wb add takes a job in, wb status lists it, wb rm takes it out.
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Exit Status Should Be    0
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Standard Output Should Contain    "kind":"job"
    Standard Output Should Contain    "name":"brakes"
    Run Wb    rm    brakes
    Exit Status Should Be    0
    Run Wb    status    --format    json
    Standard Output Should Not Contain    "kind":"job"

wb add --dry-run says what it would take in and writes nothing
    [Documentation]    Passing: wb add -n says the job it would take in, and wb status lists no job.
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -n    -m    A job that is only looked at.    --name    looked-at
    Exit Status Should Be    0
    Standard Output Should Contain    looked-at
    Run Wb    status    --format    json
    Standard Output Should Not Contain    "kind":"job"

wb answer says the planner's round that comes next
    [Documentation]    Ongoing: #443 has wb answer say what comes next for an answer to a role. Today it says nothing of an answer that goes to the planner.
    [Tags]    ongoing    WB-STORY-7    WB-ANSWER-75
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign And Answer Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    The Planner Asked One Question On The Plan    brakes
    Run Wb    answer    brakes    --suggested
    Exit Status Should Be    0
    Wb Should Say    wb start planner brakes

The officer is started on a plan of one job as any role is
    [Documentation]    Ongoing: #86 makes the officer a role that wb start starts on a plan of one job taken in by wb add (the owner, 2026-12-05). Today officer is no role of the revision.
    [Tags]    ongoing    WB-STORY-8    WB-OFFICER-11
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    Run Wb    start    -n    officer    brakes
    Exit Status Should Not Be    2
    Wb Should Say    officer
