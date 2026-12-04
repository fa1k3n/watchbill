*** Settings ***
Documentation     Story #575, the architecture as code: the models of the three repositories read as one, and meet only through a contract.
Library           ../ArchitectureLibrary.py
Test Tags         story-575


*** Test Cases ***
The model builds whole
    [Documentation]    acceptance_architecture_the_model_builds_whole. Ongoing: #607 builds it. Needs LikeC4, so it carries
    ...    likec4 and a run without LikeC4 leaves it out with --exclude likec4. WB_ARCHITECTURE_WORKSPACE names a folder
    ...    that holds watchbill, watchbill-vscode and watchbill-adapters side by side, the other two at the commits of
    ...    docs/architecture/REPOS.
    [Tags]    ongoing    likec4
    The Three Repositories Are Checked Out Side By Side
    The Other Two Should Be At The Commits Of Repos
    Likec4 Should Read The Workspace Without An Error
    Every Relationship Between Projects Should Name A Contract Of Interfaces
