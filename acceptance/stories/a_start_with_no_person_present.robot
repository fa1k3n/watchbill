*** Settings ***
Documentation     Story #649, a start with no person present: asked for by name, said in the stamp, and refused for every limit a person would otherwise have held.
Library           ../WbLibrary.py
Test Tags         story-649
Test Teardown     Close The Folder


*** Test Cases ***
With no terminal and no word that no person is present, a start is refused as before, and names how to ask for one
    [Documentation]    Ongoing: #650 names --unattended in the refusal of a start with no terminal, which WB-BUILD-7 refuses today naming #65.
    [Tags]    ongoing    WB-STORY-131
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    Start The Role    planner    ${plan}
    Exit Status Should Be    1
    The Start Should Be Refused Saying    planner    \#65    --unattended
    No Stamp Should Be On The Plan    ${plan}

A start with no person present runs the role in the foreground, and its stamp says so
    [Documentation]    Ongoing: #650 builds wb start --unattended, which starts with no terminal and ends with the session, and the stamp's line started: unattended. The session runs in a view, so it needs bubblewrap where the test runs, which #650 gives the run (the owner, 2026-12-09, gap 13 of #721).
    [Tags]    ongoing    WB-STORY-131    WB-STORY-132
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    The Key Of The Signer May Also Start Unattended
    Start The Role Unattended    planner    ${plan}
    Exit Status Should Be    0
    The Last Stamp On The Plan Should Have The Line    ${plan}    started: unattended
    Look At The Log Of The Plan    ${plan}
    Exit Status Should Be    0
    The Log Should Say The Session Ended    completed

A key that may start only with a person present cannot sign the stamp of a start with no person present
    [Documentation]    Ongoing: #650 asks the role unattended of the key that signs the stamp of an unattended start.
    [Tags]    ongoing    WB-STORY-132
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    Start The Role Unattended    planner    ${plan}
    Exit Status Should Be    1
    The Start Should Be Refused Saying    planner    ada@example.org    unattended
    No Stamp Should Be On The Plan    ${plan}

A key that may start only with no person present cannot sign the stamp of a start at a terminal
    [Documentation]    Ongoing: #650 adds the role unattended to .watchbill/signers, apart from start: today the list is refused whole, as the role is not known.
    [Tags]    ongoing    WB-STORY-132
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    The Key Of The Signer May Start Only Unattended
    Start The Role At A Terminal    planner    ${plan}
    Exit Status Should Be    1
    The Start Should Be Refused Saying    planner    ada@example.org    start
    No Stamp Should Be On The Plan    ${plan}

Past the last round of review, a reviewer is refused with no person present, and started by a person as today
    [Documentation]    Ongoing: #651 refuses an unattended reviewer past review_rounds of the rule table, as a limit. A person at a terminal decides, as today: the start works out round 3, goes on past the rounds and stamps it. The session runs in a view, so the half at a terminal needs bubblewrap where the test runs, which #650 gives the run (the owner, 2026-12-09, gap 13 of #721).
    [Tags]    ongoing    WB-STORY-133
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    The Key Of The Signer May Also Start Unattended
    The Plan Has Had Its Last Round Of Review    ${plan}
    Start The Role Unattended    reviewer    ${plan}    change=7
    Exit Status Should Be    1
    The Start Should Be Refused Saying    reviewer    limit:    review_rounds
    Start The Role At A Terminal    reviewer    ${plan}    change=7
    Wb Should Say    round 3
    The Start Should Not Be Refused For    review_rounds
    The Last Stamp On The Plan Should Have The Line    ${plan}    [stamp] reviewer round 3

A start with no person present passes no guard
    [Documentation]    Ongoing: #650 makes --unattended with a flag that passes a guard a command used wrongly, naming the flag. Today --unattended is not known, so the refusal does not name the flag of the guard.
    [Tags]    ongoing    WB-STORY-134
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    FOR    ${guard}    IN    local    kept
        Start The Role Unattended Passing The Guard    planner    ${plan}    ${guard}
        Exit Status Should Be    2
        The Refusal Should Name The Flag Of The Guard    planner    ${guard}
    END
    No Stamp Should Be On The Plan    ${plan}

Asked whether a role would start with no person present, wb lists every gate that blocks
    [Documentation]    Ongoing: #651 adds the gates of an unattended start to wb start -n, one line each: the rounds of review, an open question, a needs_person, and a session with no record of its end. #650 makes -n --unattended say nothing of the terminal.
    [Tags]    ongoing    WB-STORY-133
    A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    ${plan}=    The Plan Named    brakes
    The Key Of The Signer May Also Start Unattended
    The Plan Waits At Every Gate Of A Start With No Person Present    ${plan}
    Ask Whether The Role Would Start Unattended    reviewer    ${plan}    change=7
    Exit Status Should Be    1
    The Answer Should Block For Each Of    review_rounds    q1    needs_person    unknown
    Standard Output Should Not Contain    \#65

Each key of the rule table has a line that says where it is held with no person present
    [Documentation]    Ongoing: #651 writes docs/rules-held.md, and a test of wb's own that fails where a key of rules.yml has no line.
    [Tags]    ongoing    WB-STORY-135
    Each Key Of The Rule Table Should Have A Line In The List Of Where It Is Held


*** Keywords ***
A Plan Of One Job, Brakes, On A Runner Whose Session Ends With 0
    The Organisation Has A Runner Whose Session Ends With    0
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    A Plan Of One Job    brakes
    Every Untracked File Is Committed
    The Plan Has A Branch Of Work    brakes
