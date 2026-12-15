*** Settings ***
Documentation     Story #492, planning and plan acceptance: a job becomes a signed plan in git.
Library           ../WbLibrary.py
Test Tags         story-492
Test Teardown     Close The Folder


*** Test Cases ***
wb add and wb rm end with 2, name wb plan -b, and write nothing
    [Documentation]    Passing: #655 took wb add and wb rm away: a job is taken in only into a plan, by wb plan -b.
    [Tags]    WB-JOB-287    WB-JOB-288    WB-JOB-289
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.
    Exit Status Should Be    2
    The Refusal Of Should Say    add    wb plan -b
    Run Wb    rm    3b18e512dba79e4c
    Exit Status Should Be    2
    The Refusal Of Should Say    rm    wb plan -b
    No Ref Should Be Under    refs/watchbill/

A job left by wb add is listed under Not read, with how to move it into a plan
    [Documentation]    Passing: #655 reads a ref under refs/watchbill/jobs/ only to say how to take its text into a plan
    ...    and delete the ref; wb status writes nothing, and its JSON form has no line of kind job.
    ...    The long form names the ref in one line, and --porcelain says how to move it (#733).
    [Tags]    WB-STATUS-379    WB-STATUS-380    WB-STATUS-381
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Job Of Wb Add Is Left With The Text    The brake controller holds its torque when the pedal is released.
    Run Wb    status
    Exit Status Should Be    1
    Standard Output Should Contain    a job of wb add (before #655)
    Run Wb    status    --porcelain
    Exit Status Should Be    1
    The Ref Left Should Be Said On Standard Error With How To Move It
    Run Wb    status    --format    json
    Exit Status Should Be    1
    Standard Output Should Contain    "kind":"ref"
    Standard Output Should Not Contain    "kind":"job"
    The Ref Left Should Be As It Was

wb answer says the planner's round that comes next
    [Documentation]    Ongoing: #443 has wb answer say what comes next for an answer to a role. Today it says nothing of an answer that goes to the planner.
    [Tags]    ongoing    WB-STORY-7    WB-ANSWER-75
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign And Answer Is Named
    Run Wb    plan    -b    brakes    -m    The brake controller holds its torque when the pedal is released.
    Exit Status Should Be    0
    The Planner Asked One Question On The Plan    brakes
    Run Wb    answer    brakes    --suggested
    Exit Status Should Be    0
    Wb Should Say    wb start planner brakes

The officer is started on a plan of one job as any role is
    [Documentation]    Ongoing: #86 makes the officer a role that wb start starts on a plan of one job taken in by wb plan -b (the owner, 2026-12-05). Today officer is no role of the revision.
    [Tags]    ongoing    WB-STORY-8    WB-OFFICER-11
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    plan    -b    brakes    -m    The brake controller holds its torque when the pedal is released.
    Exit Status Should Be    0
    Run Wb    start    -n    officer    brakes
    Exit Status Should Not Be    2
    Wb Should Say    officer
