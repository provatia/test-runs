set -uo pipefail
echo "== what the runtime takes of an end"
(cd measure/end-cost && cargo build --release --quiet && for items in 3 100 300; do ./target/release/end-cost $items 300; done)
cat measure/test.rs >>crates/provatia-kernel/tests/kernel/annulment.rs
for state in after before; do
  if [ $state = before ]; then
    patch --silent -R -p1 <measure/number-4.patch || exit 1
  fi
  echo "== $state"
  cargo test --locked -p provatia-kernel --test kernel measured_reach -- --nocapture 2>&1 | grep -E "MEASURED|^error|^ +-->|panicked|test result" | cut -c1-300
done
