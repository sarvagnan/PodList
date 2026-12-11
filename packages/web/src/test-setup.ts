// React 19 checks this flag before allowing act(...) in non-Jest test runners.
;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
