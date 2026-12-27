"""Match the patterns file's rows to their transactions."""
import pandas as pd
import aml_data as d


def pattern_txns(e: pd.DataFrame) -> pd.DataFrame:
    p = d.load_patterns()
    key = ["timestamp", "from_acct", "to_acct", "amount_paid"]
    return p[["pattern_id", "typology", "detail"] + key].merge(e, on=key, how="left")
