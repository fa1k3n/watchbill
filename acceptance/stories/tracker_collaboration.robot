*** Settings ***
Documentation     Story #480, tracker collaboration: a review requested from the reviewer's identity is the person's go-ahead (#616).
Library           ../WbLibrary.py
Test Tags         story-480
Test Teardown     Close The Folder


*** Test Cases ***
A review requested by someone the organisation does not allow is ignored, and wb says so
    [Documentation]    Ongoing: #616 builds wb start reviewer --requested. With no organisation's file, no login may
    ...    pass the review gate, so the request counts for nothing: nothing is approved, and wb names who asked.
    [Tags]    ongoing    WB-STORY-125    WB-STORY-126    WB-BUILD-333    WB-BUILD-334    WB-BUILD-345
    In A Repository Set Up For Watchbill
    The Team Has A Git Server Where Requests A Review Of Change    myteam/server    mallory    reviewer-bot    14
    The Repository Uses The Adapter    myteam/server
    Run Wb    start    reviewer    --requested
    Exit Status Should Be    0
    Wb Should Say    mallory    14
    The Git Server Should Have Been Asked To Approve Nothing
