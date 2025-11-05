import asyncio
import aiohttp
import random
import time
from datetime import datetime, timezone

URL = "http://localhost:5000/logs"
TOTAL_REQUESTS = 10000  # Total number of requests to send
CONCURRENCY_LIMIT = 250    # How many requests to send at the same time

# A simple counter for successful/failed requests
class Stats:
    success: int = 0
    failed: int = 0

def generate_random_ip() -> str:
    """Generates a random, fake IP address string."""
    return f"{random.randint(0, 255)}.{random.randint(0, 255)}.{random.randint(0, 255)}.{random.randint(0, 255)}"

async def send_log(session: aiohttp.ClientSession, semaphore: asyncio.Semaphore, stats: Stats):
    """
    A single worker. It acquires the semaphore, sends one request
    with a unique IP, and releases the semaphore.
    """
    # Wait for a free slot from the semaphore
    async with semaphore:
        try:
            ip = generate_random_ip()
            timestamp = datetime.now(timezone.utc).isoformat()
            payload = {
                "ip": ip,
                "timestamp": timestamp
            }
            
            # Make the actual POST request
            async with session.post(URL, json=payload) as response:
                if response.status == 202:
                    stats.success += 1
                else:
                    stats.failed += 1
        except Exception:
            stats.failed += 1

async def main():
    """
    Sets up the concurrent workers and runs the benchmark.
    """
    # A semaphore limits the number of concurrent executions
    semaphore = asyncio.Semaphore(CONCURRENCY_LIMIT)
    stats = Stats()
    
    # We use one ClientSession for all requests for connection pooling
    async with aiohttp.ClientSession() as session:
        
        print(f"Starting benchmark...")
        print(f"Target: {URL}")
        print(f"Total Requests: {TOTAL_REQUESTS}")
        print(f"Concurrency: {CONCURRENCY_LIMIT}\n")

        # Keep track of when we start
        start_time = time.time()

        # Create a list of all the tasks to run
        tasks = []
        for _ in range(TOTAL_REQUESTS):
            task = asyncio.create_task(send_log(session, semaphore, stats))
            tasks.append(task)

        # Wait for all tasks to complete
        await asyncio.gather(*tasks)

        # Calculate results
        end_time = time.time()
        total_time = end_time - start_time
        rps = TOTAL_REQUESTS / total_time

        print("\n--- Benchmark Complete ---")
        print(f"Total Time:   {total_time:.2f} seconds")
        print(f"Successful:   {stats.success}")
        print(f"Failed:       {stats.failed}")
        print(f"Requests/Sec: {rps:.2f}")

if __name__ == "__main__":
    asyncio.run(main())