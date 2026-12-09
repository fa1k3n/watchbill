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
    Run Wb    plan    -b    brakes    -m    The brake controller holds its torque when the pedal is released.
    Exit Status Should Be    0
    Run Wb    status    brakes
    Exit Status Should Be    0
    Standard Output Should Contain    brakes
    Standard Output Should Not Contain    not in the flow

A round that ends needing a person, with no question open, is said as the person's move
    [Documentation]    Ongoing: #722 makes a needs_person of a role other than the planner, with no question open, the person's move, as it was before #557: N in wb status, the reason and the command to go on in wb status <plan>, and move person in the JSON form, format 1. Today it is said as the next round's, an agent's move. The command names the coder, the role the order of the roles gives after the tests (the owner, 2026-12-09, gap 18b of #721).
    [Tags]    ongoing    WB-STATUS-394    WB-STATUS-395    WB-STATUS-396
    A Plan Of One Job, Brakes, Set Up For Watchbill
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    Run Wb    accept    ${plan}
    Exit Status Should Be    0
    The Tester Of The Plan Ended Its Round Needing A Person    ${plan}
    Run Wb    status
    Exit Status Should Be    0
    Standard Output Should Contain    Plans waiting for you
    Standard Output Should Contain    needs a person (tester round 1
    Standard Output Should Not Contain    next:
    Standard Output Should Not Contain    Cargo.toml
    Run Wb    status    -s
    Exit Status Should Be    0
    Standard Output Should Match    ^.N [0-9a-f]
    Run Wb    status    ${plan}
    Exit Status Should Be    0
    Standard Output Should Contain    waits for: person (The view holds no Cargo.toml
    Standard Output Should Contain    (use "wb start coder ${plan}" to go on
    Standard Output Should Not Contain    next:
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Every Line Of Standard Output Should Carry Format 1
    The Move Of The Plan Should Be    ${plan}    person    needs_person
    The Plan Should Wait For    ${plan}    person    needs_person

A planner's round that ends needing a person, with no question open, stays the planner's next round
    [Documentation]    Passing: #557 made it the planner's next round, which a person starts with wb start planner, and #722 keeps it so (WB-STATUS-398).
    [Tags]    WB-STATUS-398
    A Plan Of One Job, Brakes, Set Up For Watchbill
    ${plan}=    The Plan Named    brakes
    The Planner Of The Plan Ended Its Round Needing A Person    ${plan}
    Run Wb    status
    Exit Status Should Be    0
    Standard Output Should Contain    Plans waiting for you
    Standard Output Should Contain    next: planner round 2 (wb start planner ${plan})
    Standard Output Should Not Contain    needs a person (
    Run Wb    status    --format    json
    Exit Status Should Be    0
    The Move Of The Plan Should Be    ${plan}    person    look
    The Plan Should Wait For    ${plan}    planner    needs_person

wb accept of a plan's file with questions open says so in one line and names wb answer
    [Documentation]    Ongoing: #725 makes the refusal one line, with the command that fits: the questions open are answered with wb answer. Today wb accept prints every question whole and escaped, and says to answer them in the file. With -v it names the questions, one to a line, never their text.
    [Tags]    ongoing    WB-TASK-263    WB-TASK-266    WB-TASK-267
    A Plan Of One Job, Brakes, Set Up For Watchbill, With A Person Who May Answer
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions In The File Of The Plan    ${plan}
    Run Wb    accept    ${plan}
    The Refusal Of Should Say    accept    ${plan} has 2 questions open. Nothing written. Answer them with "wb answer ${plan}".
    Exit Status Should Be    1
    Standard Error Should Be One Line
    Standard Error Should Not Contain    Which brake
    Standard Error Should Not Contain    Why it matters
    Standard Error Should Not Contain    \\n
    Standard Error Should Not Contain    in the file
    No Ref Should Be Under    refs/tags/watchbill/accept/
    Run Wb    accept    -v    ${plan}
    The Refusal Of Should Say    accept    ${plan} has 2 questions open.
    Exit Status Should Be    1
    The Lines After The Refusal Should Be The Names    ${plan}.q1    ${plan}.q2
    Standard Error Should Not Contain    Which brake
    No Ref Should Be Under    refs/tags/watchbill/accept/

wb accept of a plan's file whose answers are not folded in says so in one line and names the planner's round
    [Documentation]    Ongoing: #725, as above, where every question is answered and no planner's round has folded the answers into the plan's file: the next step is wb start planner, as wb status says (WB-STATUS-341). Today wb accept prints every question and says to answer them in the file. With -v it names the questions answered, never their text.
    [Tags]    ongoing    WB-TASK-264    WB-TASK-266    WB-TASK-267
    A Plan Of One Job, Brakes, Set Up For Watchbill, With A Person Who May Answer
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions In The File Of The Plan    ${plan}
    The Person Answered Every Question Of The Plan    ${plan}
    Run Wb    accept    ${plan}
    The Refusal Of Should Say    accept    the answers of ${plan} are not folded in yet. Nothing written. Fold them in with "wb start planner ${plan}".
    Exit Status Should Be    1
    Standard Error Should Be One Line
    Standard Error Should Not Contain    Which brake
    Standard Error Should Not Contain    Why it matters
    Standard Error Should Not Contain    \\n
    No Ref Should Be Under    refs/tags/watchbill/accept/
    Run Wb    accept    -v    ${plan}
    The Refusal Of Should Say    accept    the answers of ${plan} are not folded in yet.
    Exit Status Should Be    1
    The Lines After The Refusal Should Be The Names    ${plan}.q1    ${plan}.q2
    Standard Error Should Not Contain    Which brake
    No Ref Should Be Under    refs/tags/watchbill/accept/


*** Keywords ***
A Plan Of One Job, Brakes, Set Up For Watchbill
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Plan Of One Job    brakes
    Every Untracked File Is Committed
    The Plan Has A Branch Of Work    brakes

A Plan Of One Job, Brakes, Set Up For Watchbill, With A Person Who May Answer
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign And Answer Is Named
    A Plan Of One Job    brakes
    Every Untracked File Is Committed
    The Plan Has A Branch Of Work    brakes
